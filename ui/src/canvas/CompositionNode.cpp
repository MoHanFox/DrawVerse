#include <map>
#include <QSGMaterialShader>
#include <QSGMaterial>
#include <QSGTexture>
#include "CompositionNode.h"
#include "platform/InteractionTrace.h"
#include <QQuickWindow>
#include <QCoreApplication>
#include <QPointer>
#include <QFile>
#include <QSGRendererInterface>
#include <QtEndian>
#include <QSet>
#include <array>
#include <algorithm>
#include <cmath>
#include <cstring>
#include <map>
#include <tuple>
namespace {
std::atomic<quint64> releasedTextureSerial{0};
std::atomic<bool> budgetNotificationQueued{false};
[[maybe_unused]] void notifyPayloadReleased(){
    ++releasedTextureSerial;
    auto *app=QCoreApplication::instance();
    if(!app || budgetNotificationQueued.exchange(true))return;
    if(!QMetaObject::invokeMethod(app,[]{
        budgetNotificationQueued=false;
        if(auto *notifier=CompositionNode::budgetNotifier())emit notifier->resourcesReleased();
    },Qt::QueuedConnection))budgetNotificationQueued=false;
}
}
CompositionBudgetNotifier *CompositionNode::budgetNotifier(){
    static QPointer<CompositionBudgetNotifier> value;
    if(!value && QCoreApplication::instance())value=new CompositionBudgetNotifier(QCoreApplication::instance());
    return value;
}
quint64 CompositionNode::releasedPayloadSerial(){return releasedTextureSerial.load();}
bool CompositionNode::supportsWindow(QQuickWindow *window){
#ifdef DRAWVERSE_HAS_COMPOSITION_RHI
    return window && window->rendererInterface()->graphicsApi()==QSGRendererInterface::Direct3D11;
#else
    Q_UNUSED(window);return false;
#endif
}
#ifdef DRAWVERSE_HAS_COMPOSITION_RHI
#include <rhi/qrhi.h>
#ifdef Q_OS_WIN
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <d3d11_4.h>
#include <wrl/client.h>
#include <dxgi1_4.h>
#endif
static void initializeCompositionResources(){Q_INIT_RESOURCE(composition_shaders);Q_INIT_RESOURCE(composition_precise_shaders);}

namespace {
auto &reservedTextureBytes=CompositionBudget::gpuReservedBytes;
// Reserve payload for the current allocation plus every possible deferred frame.
// This is deliberately conservative; driver overhead is not a payload byte count.
class TextureReservation final {
public:
    ~TextureReservation(){release();}
    bool grow(quint64 value){
        if(value<=bytes)return true;
        const auto extra=value-bytes;auto current=reservedTextureBytes.load();
        do{if(current>CompositionBudget::gpuBytes.load() || extra>CompositionBudget::gpuBytes.load()-current)return false;}
        while(!reservedTextureBytes.compare_exchange_weak(current,current+extra));
        bytes=value;return true;
    }
    void release(){if(!released.exchange(true) && bytes){reservedTextureBytes.fetch_sub(bytes);notifyPayloadReleased();}}
    void retire(QQuickWindow *window,int frames,const std::shared_ptr<TextureReservation> &self){
        const auto done=[self]{self->release();for(const auto &c:self->connections)QObject::disconnect(c);};
        connections[0]=QObject::connect(window,&QQuickWindow::beforeRendering,window,[self,frames,done]()mutable{if(--frames<=0)done();},Qt::DirectConnection);
        connections[1]=QObject::connect(window,&QQuickWindow::sceneGraphInvalidated,window,done,Qt::DirectConnection);
        connections[2]=QObject::connect(window,&QObject::destroyed,done);
    }
private:
    quint64 bytes=0;
    std::atomic<bool> released{false};
    std::array<QMetaObject::Connection,3> connections;
};
// A material is immutable for the lifetime of the Rust lease. Resource
// identities remain valid even after a preset has been replaced or deleted.
static bool sameInkResources(const InkMaterial &a,const InkMaterial &b){
    return a.mask==b.mask && a.paper==b.paper && a.width==b.width && a.height==b.height &&
        a.periodX==b.periodX && a.periodY==b.periodY;
}
#ifdef Q_OS_WIN
using Microsoft::WRL::ComPtr;
struct SharedInkResource {
    TextureReservation reservation;
    std::shared_ptr<const CompositionTileData> lease;
    LUID adapter{};
    ComPtr<ID3D11Device> producer;
    ComPtr<ID3D11Fence> ready;
    struct Plane {
        ComPtr<ID3D11Texture2D> texture;
        // Legacy DXGI handle is owned by the resource, not CloseHandle.
        HANDLE handle=nullptr;
        bool create(ID3D11Device *device,DXGI_FORMAT format,UINT w,UINT h,const void *src,UINT stride){
            if(!src)return true;
            if(!w || !h || w>2048 || h>2048)return false;
            D3D11_TEXTURE2D_DESC desc{};
            desc.Width=w;desc.Height=h;desc.MipLevels=1;desc.ArraySize=1;
            desc.Format=format;desc.SampleDesc.Count=1;
            desc.Usage=D3D11_USAGE_DEFAULT;
            desc.BindFlags=D3D11_BIND_SHADER_RESOURCE;
            desc.MiscFlags=D3D11_RESOURCE_MISC_SHARED;
            D3D11_SUBRESOURCE_DATA initial{src,w*stride,0};
            if(FAILED(device->CreateTexture2D(&desc,&initial,&texture)))return false;
            ComPtr<IDXGIResource> resource;
            return SUCCEEDED(texture.As(&resource)) && SUCCEEDED(resource->GetSharedHandle(&handle)) && handle;
        }
    } mask,paper;
    bool initialize(ID3D11Device *device,const std::shared_ptr<const CompositionTileData> &source){
        const auto &mat=source->material;
        const auto bytes=quint64(mat.width)*mat.height+quint64(mat.periodX)*mat.periodY*4;
        if(!bytes || !reservation.grow(bytes))return false;
        ComPtr<ID3D11Device5> modern;
        ComPtr<ID3D11DeviceContext4> context;
        ComPtr<ID3D11DeviceContext> immediate;
        device->GetImmediateContext(&immediate);
        if(!immediate || FAILED(immediate.As(&context)) || FAILED(device->QueryInterface(IID_PPV_ARGS(&modern))) ||
           FAILED(modern->CreateFence(0,D3D11_FENCE_FLAG_SHARED,IID_PPV_ARGS(&ready))))return false;
        if(!mask.create(device,DXGI_FORMAT_R8_UNORM,mat.width,mat.height,mat.mask,1) ||
           !paper.create(device,DXGI_FORMAT_R32_FLOAT,mat.periodX,mat.periodY,mat.paper,4))return false;
        // Only publish after scheduling the initial writes. Readers never
        // block another window's render thread waiting for this fence.
        if(FAILED(context->Signal(ready.Get(),1)))return false;
        context->Flush();
        producer=device;
        lease=source;
        return true;
    }
    bool orderRead(ID3D11Device *device) const {
        const auto value=ready->GetCompletedValue();
        if(value==1)return true;
        if(value!=0)return false; // Removed device.
        if(device==producer.Get())return true; // Same immediate queue.
        ComPtr<ID3D11Device5> consumer;
        ComPtr<ID3D11DeviceContext> immediate;
        ComPtr<ID3D11DeviceContext4> context;
        device->GetImmediateContext(&immediate);
        if(!immediate || FAILED(immediate.As(&context)) ||
           FAILED(device->QueryInterface(IID_PPV_ARGS(&consumer))))return false;
        HANDLE handle=nullptr;
        if(FAILED(ready->CreateSharedHandle(nullptr,GENERIC_ALL,nullptr,&handle)))return false;
        ComPtr<ID3D11Fence> imported;
        const auto opened=consumer->OpenSharedFence(handle,IID_PPV_ARGS(&imported));
        CloseHandle(handle);
        return SUCCEEDED(opened) && SUCCEEDED(context->Wait(imported.Get(),1));
    }
    static std::shared_ptr<SharedInkResource> acquire(ID3D11Device *device,
            const std::shared_ptr<const CompositionTileData> &source,bool &created){
        if(!device || (device->GetCreationFlags() & D3D11_CREATE_DEVICE_SINGLETHREADED))return {};
        ComPtr<IDXGIDevice> dxgi;
        ComPtr<IDXGIAdapter> adapterObject;
        DXGI_ADAPTER_DESC desc{};
        if(FAILED(device->QueryInterface(IID_PPV_ARGS(&dxgi))) || FAILED(dxgi->GetAdapter(&adapterObject)) ||
           FAILED(adapterObject->GetDesc(&desc)))return {};
        static std::mutex registryMutex;
        static std::vector<std::weak_ptr<SharedInkResource>> registry;
        std::shared_ptr<SharedInkResource> match;
        {
            std::lock_guard lock(registryMutex);
            std::erase_if(registry,[](const auto &w){return w.expired();});
            for(auto &weak:registry){
                auto p=weak.lock();
                if(p && p->adapter.HighPart==desc.AdapterLuid.HighPart && p->adapter.LowPart==desc.AdapterLuid.LowPart &&
                   sameInkResources(p->lease->material,source->material)){
                    match=std::move(p);
                    break;
                }
            }
        }
        // Never hold a process-wide lock during a driver call or allocation.
        if(match && match->orderRead(device))return match;
        auto result=std::make_shared<SharedInkResource>();
        result->adapter=desc.AdapterLuid;
        if(!result->initialize(device,source))return {};
        created=true;
        std::lock_guard lock(registryMutex);
        registry.emplace_back(result);
        return result;
    }
};
// Each QRhi and its bindings remain local to the owning render thread.
struct InkViews {
    std::shared_ptr<SharedInkResource> shared;
    struct View {
        ComPtr<ID3D11Texture2D> local;
        std::unique_ptr<QRhiTexture> texture;
        bool open(QRhi *rhi,ID3D11Device *device,bool same,const SharedInkResource::Plane &plane,QRhiTexture::Format format){
            if(!plane.texture)return true;
            if(same)local=plane.texture;
            else if(FAILED(device->OpenSharedResource(plane.handle,IID_PPV_ARGS(&local))))return false;
            D3D11_TEXTURE2D_DESC desc{};
            local->GetDesc(&desc);
            texture.reset(rhi->newTexture(format,{int(desc.Width),int(desc.Height)}));
            return texture->createFrom({quint64(quintptr(local.Get())),0});
        }
    } mask,paper;
    std::unique_ptr<QRhiShaderResourceBindings> bindings;
};
#endif
struct Parameters {
    std::array<qint32,4> dimensions{},source{},mask{},sourceOrigin{},maskOrigin{};
    std::array<float,4> factors{},transformBounds{},transformInfo{};
    std::array<double,4> inverse0{},inverse1{},inverse2{};
    std::array<float,4> adjustmentSettings{},adjustmentMode{};
    std::array<qint32,4> page{};
    std::array<quint32,4> blendFlags{},sourceRanges{},backdropRanges{};
    void setRanges(const CompositionPacket &packet,int i){
        if(packet.ranges.isEmpty())return;
        const auto &words=packet.ranges[i];
        blendFlags[0]=words[0];
        factors[2]=packet.nodes[i].opacity;
        for(int c=0;c<4;++c){
            sourceRanges[c]=words[1+c*2];
            backdropRanges[c]=words[2+c*2];
            blendFlags[1]|=sourceRanges[c]|backdropRanges[c];
        }
    }
};
static_assert(sizeof(Parameters)==320);
static_assert(offsetof(Parameters,inverse0)==128 && offsetof(Parameters,inverse1)==160 && offsetof(Parameters,inverse2)==192);
class DirectTexture final : public QSGTexture {
public:
    QRhiTexture *value=nullptr;
    qint64 comparisonKey()const override{return qint64(quintptr(value));}
    QRhiTexture *rhiTexture()const override{return value;}
    QSize textureSize()const override{return value?value->pixelSize():QSize();}
    bool hasAlphaChannel()const override{return true;}
    bool hasMipmaps()const override{return value && value->flags().testFlag(QRhiTexture::MipMapped);}
};
struct Target {
    std::unique_ptr<QRhiTexture> texture;
    std::unique_ptr<QRhiRenderPassDescriptor> pass;
    std::unique_ptr<QRhiTextureRenderTarget> target;
};
struct Pass {
    std::unique_ptr<QRhiBuffer> uniform;
    std::unique_ptr<QRhiShaderResourceBindings> bindings;
    QRhiGraphicsPipeline *pipeline=nullptr;
    Parameters parameters;
    int output=0,sourceNode=-1,partIndex=-1;
    QRhiTexture *filterTexture=nullptr;
    int saveBranch=-1,restoreBranch=-1;
    bool mesh=false,precise=false;
};
struct PageMap {
    bool needsUpload=true;
    std::unique_ptr<QRhiTexture> texture;
    QByteArray bytes;
    QSize size;
    QPoint origin;
};
class CanvasDisplayMaterial final : public QSGMaterial {
public:
    QSGTexture *source=nullptr;
    CanvasDisplayMaterial(){setFlag(Blending);}
    QSGMaterialType *type()const override{static QSGMaterialType id;return &id;}
    int compare(const QSGMaterial *other)const override{
        return this==other?0:std::less<const QSGMaterial*>{}(this,other)?-1:1;
    }
    class Shader final : public QSGMaterialShader {
    public:
        Shader(){
            setShaderFileName(VertexStage,QStringLiteral(":/shaders/canvas-display.vert.qsb"));
            setShaderFileName(FragmentStage,QStringLiteral(":/shaders/canvas-display.frag.qsb"));
        }
        bool updateUniformData(RenderState &state,QSGMaterial *,QSGMaterial *)override{
            auto *bytes=state.uniformData();
            const auto matrix=state.combinedMatrix();
            const float opacity=state.opacity();
            std::memcpy(bytes->data(),matrix.constData(),64);
            std::memcpy(bytes->data()+64,&opacity,sizeof(opacity));
            return true;
        }
        void updateSampledImage(RenderState &,int binding,QSGTexture **image,QSGMaterial *m,QSGMaterial *)override{
            if(binding==1)*image=static_cast<CanvasDisplayMaterial*>(m)->source;
        }
    };
    QSGMaterialShader *createShader(QSGRendererInterface::RenderMode)const override{return new Shader;}
};
class RhiCompositionNode final : public CompositionNode {
public:
    RhiCompositionNode(QQuickWindow *w,CompositionPacketPtr p,std::shared_ptr<CompositionCounters> c,std::function<void(QString,CompositionPacketPtr)> f,std::function<void(CompositionPacketPtr)> a)
        :window(w),packet(std::move(p)),counters(std::move(c)),fallback(std::move(f)),adoption(std::move(a)){
        auto *quad=new QSGGeometry(QSGGeometry::defaultAttributes_TexturedPoint2D(),4);
        QSGGeometry::updateTexturedRectGeometry(quad,{},QRectF(0,0,1,1));
        setGeometry(quad);setFlag(OwnsGeometry);
        auto *displayMaterial=new CanvasDisplayMaterial;
        displayMaterial->source=&texture;
        setMaterial(displayMaterial);setFlag(OwnsMaterial);
    }
    ~RhiCompositionNode()override{
        QObject::disconnect(connection);
        QObject::disconnect(adoptionConnection);
        dropIsolation();
        if(branch.budget)branch.budget->retire(window,inFlightFrames+2,branch.budget);
        if(reservation)reservation->retire(window,inFlightFrames+2,reservation);
    }
    bool initialize(){
        if(qEnvironmentVariable("DRAWVERSE_COMPOSITION_FAIL")=="init")return fail("CPU: injected composition initialization failure");
        auto *ri=window->rendererInterface();
        if(ri->graphicsApi()!=QSGRendererInterface::Direct3D11)return fail("CPU: composition requires D3D11");
        rhi=static_cast<QRhi*>(ri->getResource(window,QSGRendererInterface::RhiResource));
        if(!rhi || !rhi->isTextureFormatSupported(QRhiTexture::RGBA32F,QRhiTexture::RenderTarget) ||
           rhi->resourceLimit(QRhi::TextureSizeMax)<4096)return fail("CPU: composition format/extent capability");
        counters->maxTextureEdge=CompositionNode::textureLimit(window);
        const auto source=[](const char *name){QFile file(name);if(!file.open(QIODevice::ReadOnly))return QShader{};return QShader::fromSerialized(file.readAll());};
        vertex=source(":/composition/composition.vert.qsb");fragment=source(":/composition/composition.frag.qsb");meshVertex=source(":/composition/composition_transform.vert.qsb");
        if(!vertex.isValid() || !fragment.isValid() || !meshVertex.isValid())return fail("CPU: composition shaders unavailable");
        sampler.reset(rhi->newSampler(QRhiSampler::Nearest,QRhiSampler::Nearest,QRhiSampler::None,QRhiSampler::ClampToEdge,QRhiSampler::ClampToEdge));
        if(!sampler->create())return fail("CPU: composition sampler allocation");
        bool doubles=false;
#ifdef Q_OS_WIN
        auto *device=static_cast<ID3D11Device*>(ri->getResource(window,QSGRendererInterface::DeviceResource));
        D3D11_FEATURE_DATA_DOUBLES basic{};D3D11_FEATURE_DATA_D3D11_OPTIONS options{};
        doubles=device && SUCCEEDED(device->CheckFeatureSupport(D3D11_FEATURE_DOUBLES,&basic,sizeof(basic))) && basic.DoublePrecisionFloatShaderOps &&
            SUCCEEDED(device->CheckFeatureSupport(D3D11_FEATURE_D3D11_OPTIONS,&options,sizeof(options))) && options.ExtendedDoublesShaderInstructions;
#endif
        preciseFragment=source(":/composition/composition_precise.frag.qsb");warpFragment=source(":/composition/composition_warp.frag.qsb");
        counters->preciseTransform=doubles && qEnvironmentVariable("DRAWVERSE_COMPOSITION_FAIL")!="precision" && preciseFragment.isValid() && warpFragment.isValid()?1:-1;
        const int frameSlots=rhi->resourceLimit(QRhi::FramesInFlight);
        if(frameSlots<1 || frameSlots>8)return fail("CPU: composition in-flight budget");
        inFlightFrames=frameSlots;reservation=std::make_shared<TextureReservation>();
        const auto budget=CompositionBudget::gpuBytes.load(),used=reservedTextureBytes.load();
        // Leave space for the transient raster and linked-mask targets.
        // Smaller pages reduce atlas and surface costs, but increase bindings.
        const auto available=budget-std::min(used,budget);
        int bestEdge=0;quint64 bestCost=~quint64(0);
        for(int edge:{0,1024,512,256,128,64}){
            budgetEdge=edge;capacityPacket.reset();
            const auto work=workSize(packet);
            const auto cost=payloadCharge(packet,requiredAtlasCapacity(packet));
            // D3D11 can reject a single multi-GiB texture even when the
            // aggregate VRAM budget fits. Prefer paging over CPU fallback.
            if(rhi->backend()==QRhi::D3D11 && requiredAtlasCapacity(packet)>16384 && edge!=64)continue;
            if(cost<bestCost){bestEdge=edge;bestCost=cost;}
            if(cost+quint64(work.width())*work.height()*32<=available){bestEdge=edge;break;}
            if(cost<=available && bestEdge==edge && edge && edge<=256)break;
            // Sparse pages can fit at a smaller edge even after a local cost increase.
        }
        budgetEdge=bestEdge;capacityPacket.reset();
        atlasCapacity=historyAtlasCapacity(packet);
        if(!reserveTargets(packet))return false;
        if(!allocateAtlas(atlasCapacity))return fail("CPU: composition atlas allocation");
        slotIds.resize(size_t(atlasCapacity));slotUse.resize(size_t(atlasCapacity));
        slotVersions.resize(size_t(atlasCapacity));

        adjustmentLut.reset(rhi->newTexture(QRhiTexture::RGBA32F,{1024,5}));
        if(!adjustmentLut->create())return fail("CPU: adjustment LUT allocation");
        staging.resize(frameSlots);
        connection=QObject::connect(window,&QQuickWindow::beforeRendering,window,[this]{record();},Qt::DirectConnection);
        adoptionConnection=QObject::connect(window,&QQuickWindow::afterRendering,window,[this]{
            const auto wanted=counters->handoffRevision.load();
            if(wanted && rendered && !failed && !rect().isEmpty() && renderedPacket==packet && !packet->preview &&
               packet->info.key.revision>=wanted && adoptedPacket!=packet){adoptedPacket=packet;adoption(packet);}
        },Qt::DirectConnection);
        auto p=std::move(packet);if(!sync(std::move(p)))return false;
        // Layout-only bindings and compatible pass descriptors outlive every
        // per-frame binding. Compile once while preparing the original source,
        // before the first edit, rather than creating pipelines on each Move.
        pipelineLayout.reset(rhi->newShaderResourceBindings());pipelineLayout->setBindings({
            QRhiShaderResourceBinding::uniformBuffer(0,QRhiShaderResourceBinding::VertexStage|QRhiShaderResourceBinding::FragmentStage,nullptr,0,sizeof(Parameters)),
            QRhiShaderResourceBinding::sampledTexture(1,QRhiShaderResourceBinding::FragmentStage,nullptr,nullptr),
            QRhiShaderResourceBinding::sampledTexture(2,QRhiShaderResourceBinding::FragmentStage,nullptr,nullptr),
            QRhiShaderResourceBinding::sampledTexture(3,QRhiShaderResourceBinding::FragmentStage,nullptr,nullptr),
            QRhiShaderResourceBinding::sampledTexture(4,QRhiShaderResourceBinding::FragmentStage,nullptr,nullptr),
            QRhiShaderResourceBinding::sampledTexture(5,QRhiShaderResourceBinding::FragmentStage,nullptr,nullptr),
            QRhiShaderResourceBinding::sampledTexture(6,QRhiShaderResourceBinding::FragmentStage,nullptr,nullptr),
            QRhiShaderResourceBinding::sampledTexture(7,QRhiShaderResourceBinding::FragmentStage,nullptr,nullptr),
            QRhiShaderResourceBinding::sampledTexture(8,QRhiShaderResourceBinding::FragmentStage,nullptr,nullptr),
            QRhiShaderResourceBinding::sampledTexture(9,QRhiShaderResourceBinding::FragmentStage,nullptr,nullptr),
            QRhiShaderResourceBinding::sampledTexture(10,QRhiShaderResourceBinding::FragmentStage,nullptr,nullptr)});
        if(!pipelineLayout->create())return fail("CPU: composition pipeline layout allocation");
        pipelinePasses[0].reset(linear[0].pass->newCompatibleRenderPassDescriptor());
        pipelinePasses[1].reset(display.pass->newCompatibleRenderPassDescriptor());
        if(!pipeline(0) || !pipeline(1))return fail("CPU: composition pipeline allocation");
        if(counters->preciseTransform.load()==1 && (!pipeline(2) || !pipeline(3))){
            counters->preciseTransform=-1;pipelines[2].reset();pipelines[3].reset();
        }
        return true;
    }
    bool sync(CompositionPacketPtr p)override{
        if(failed || !p || p->info.key.device_epoch!=(packet?packet->info.key.device_epoch:p->info.key.device_epoch))return false;
        if(packet && p->info.key.document_generation==packet->info.key.document_generation &&
           p->info.key.request_id<packet->info.key.request_id)return true;
        if(packet==p)return true;
        const QRect pending=dirty?changed:QRect();
        updateDirty(p);changed=changed.united(pending);packet=std::move(p);dirty=true;
        counters->epoch=packet->info.key.device_epoch;counters->request=packet->info.key.request_id;
        return prepareTargets();
    }
    // beforeRendering fills the target before Qt samples it, including after resize.
    bool ready()const override{return display.texture && !failed;}
private:
    bool fail(const char *message){if(!failed){failed=true;++counters->failures;fallback(QString::fromUtf8(message),packet);}return false;}
    bool mipDisplay(const CompositionPacketPtr &p)const{
        return p->nodes.size()>=16 && p->pixels==QSize(int(p->info.document_width),int(p->info.document_height))
            && rhi->isFeatureSupported(QRhi::NPOTTextureRepeat);
    }
    bool createTarget(Target &t,QRhiTexture::Format format,QSize size){
        auto flags=QRhiTexture::RenderTarget|QRhiTexture::UsedAsTransferSource;
        if(&t==&display && mipDisplay(packet))flags|=QRhiTexture::MipMapped|QRhiTexture::UsedWithGenerateMips;
        t.texture.reset(rhi->newTexture(format,size,1,flags));
        if(!t.texture->create())return false;
        t.target.reset(rhi->newTextureRenderTarget(QRhiTextureRenderTargetDescription(QRhiColorAttachment(t.texture.get()))));
        t.target->setFlags(QRhiTextureRenderTarget::PreserveColorContents);
        t.pass.reset(t.target->newCompatibleRenderPassDescriptor());t.target->setRenderPassDescriptor(t.pass.get());
        return t.target->create();
    }
    QRect pageSourceRect(const CompositionPacketPtr &p,int node,const QRect &rect)const{
        if(p->adjustment && p->adjustment->kind>=3 && p->adjustment->kind<=10 && p->adjustment->node==node){
            const auto kind=p->adjustment->kind;
            const int reach=(kind==7 || kind==10)?2:kind==8?0:int(p->adjustment->parameters[0])+1;
            return rect.adjusted(-reach,-reach,reach,reach);
        }
        if(!p->part(node))return rect;
        const auto &t=*p->part(node);
        if(t.geometry.warp){
            const auto *v=reinterpret_cast<const float*>(t.vertices.constData());
            double u0=1,v0=1,u1=0,v1=0;bool found=false;
            for(quint32 y=0;y+1<t.display.rows;++y)for(quint32 x=0;x+1<t.display.columns;++x){
                const quint32 a=y*t.display.columns+x,b=a+1,c=a+t.display.columns,d=c+1;
                for(const auto tri:std::array<std::array<quint32,3>,2>{{{a,b,d},{a,d,c}}}){
                    float x0=INFINITY,y0=INFINITY,x1=-INFINITY,y1=-INFINITY;
                    for(auto i:tri){x0=std::min(x0,v[i*4]);y0=std::min(y0,v[i*4+1]);x1=std::max(x1,v[i*4]);y1=std::max(y1,v[i*4+1]);}
                    if(x1<rect.left() || y1<rect.top() || x0>rect.right()+1 || y0>rect.bottom()+1)continue;
                    found=true;
                    for(auto i:tri){u0=std::min(u0,double(v[i*4+2]));v0=std::min(v0,double(v[i*4+3]));u1=std::max(u1,double(v[i*4+2]));v1=std::max(v1,double(v[i*4+3]));}
                }
            }
            if(!found)return QRect(-8,-8,1,1);
            return QRectF(t.sourceBounds.x()+u0*t.sourceBounds.width(),t.sourceBounds.y()+v0*t.sourceBounds.height(),(u1-u0)*t.sourceBounds.width(),(v1-v0)*t.sourceBounds.height()).toAlignedRect().adjusted(-3,-3,3,3);
        }
        const auto &m=t.display.inverse;
        QRectF bounds;bool first=true;double sign=0;
        for(const QPointF corner:{QPointF(rect.left(),rect.top()),QPointF(rect.right()+1,rect.top()),QPointF(rect.left(),rect.bottom()+1),QPointF(rect.right()+1,rect.bottom()+1)}){
            const double z=m[6]*corner.x()+m[7]*corner.y()+m[8];
            if(!std::isfinite(z) || std::abs(z)<1e-12 || (sign && sign*z<0))return t.sourceBounds.toAlignedRect().adjusted(-2,-2,2,2);
            sign=z;
            const QPointF uv((m[0]*corner.x()+m[1]*corner.y()+m[2])/z,(m[3]*corner.x()+m[4]*corner.y()+m[5])/z);
            const QPointF point(t.sourceBounds.x()+uv.x()*t.sourceBounds.width(),t.sourceBounds.y()+uv.y()*t.sourceBounds.height());
            if(first){bounds=QRectF(point,QSizeF(.000001,.000001));first=false;}else bounds=bounds.united(QRectF(point,QSizeF(.000001,.000001)));
        }
        return bounds.intersected(t.sourceBounds.adjusted(-3,-3,3,3)).toAlignedRect().adjusted(-3,-3,3,3);
    }
    QVector<int> pageTiles(const CompositionPacketPtr &p,const QRect &rect)const{
        QVector<int> result;
        for(int n=0;n<p->nodes.size();++n){
            const auto &node=p->nodes[n];const auto source=pageSourceRect(p,n,rect);
            for(quint32 i=node.first_tile;i<node.first_tile+node.tile_count;++i){
                const auto &tile=p->tiles[int(i)];
                const qint64 x=qint64(tile.tile_x)*64+node.offset_x,y=qint64(tile.tile_y)*64+node.offset_y;
                if((x<qint64(source.right())+1 && y<qint64(source.bottom())+1 && x+64>source.left() && y+64>source.top()) ||
                   (!p->selectionAlpha.isEmpty() && p->part(n) && rect.intersects(QRect(int(x),int(y),64,64))))result.append(int(i));
            }
        }
        return result;
    }
    int requiredAtlasCapacity(const CompositionPacketPtr &p)const{
        if(capacityPacket==p)return capacityValue;
        needsInk=rhi->backend()==QRhi::D3D11 && std::any_of(p->data.cbegin(),p->data.cend(),
            [](const auto &d){return d && (d->plane || !d->dabs.isEmpty());});
        if(renderedPacket && p->tiles.constData()==renderedPacket->tiles.constData() &&
           p->tiles.size()==renderedPacket->tiles.size() && capacityPacket &&
           capacityPacket->tiles.constData()==p->tiles.constData() && paged(p) &&
           atlasCapacity>=capacityTotal && atlasCapacity<=slotLimit()){
            capacityPacket=p;capacityValue=atlasCapacity;return capacityValue;
        }
        QSet<quint64> allSources;for(const auto &tile:p->tiles)allSources.insert(tile.content_id);
        capacityTotal=int(allSources.size());
        // A resident atlas covering every source also covers any warped page.
        if(paged(p) && atlasCapacity>=capacityTotal && atlasCapacity<=slotLimit() && atlasCapacity>0){
            capacityPacket=p;capacityValue=atlasCapacity;return capacityValue;
        }
        int count=0;
        if(paged(p)){
            const auto work=workSize(p);
            for(int y=0;y<int(p->info.document_height);y+=work.height())for(int x=0;x<int(p->info.document_width);x+=work.width()){
                QSet<quint64> sources;for(int i:pageTiles(p,QRect({x,y},work)))sources.insert(p->tiles[i].content_id);
                count=std::max(count,int(sources.size()));
            }
        }else{QSet<quint64> sources;for(const auto &tile:p->tiles)sources.insert(tile.content_id);count=int(sources.size());}
        capacityPacket=p;capacityValue=count<=32?32:std::min(CompositionBudget::maxTiles,((count+std::min(512,count/8)+255)/256)*256);
        return capacityValue;
    }
    QSize atlasSize(int capacity)const{
        const int rows=rhi->resourceLimit(QRhi::TextureSizeMax)/64;
        int columns=32;while((capacity+columns-1)/columns>rows && columns<rows)columns*=2;
        return {columns*64,((capacity+columns-1)/columns)*64};
    }
    QSize workSize(const CompositionPacketPtr &p)const{
        const QSize doc(int(p->info.document_width),int(p->info.document_height));
        const int edge=budgetEdge?budgetEdge:1024;
        return paged(p)?QSize(std::min(edge,doc.width()),std::min(edge,doc.height())):doc;
    }
    int budgetEdge=0;
    bool paged(const CompositionPacketPtr &p)const{
        return budgetEdge || p->info.document_width>8192 || p->info.document_height>8192 ||
            quint64(p->info.document_width)*p->info.document_height>16777216;
    }
    static bool compositeSource(const CompositionPacketPtr &p){
        if(!p->transform)return false;
        const auto &n=p->nodes[p->transform->node];
        return !p->selectionAlpha.isEmpty() || !p->parts.isEmpty() || !p->operations.isEmpty() || quint32(n.reserved)!=0 || n.mask_index<quint32(p->nodes.size());
    }
    quint64 payloadCharge(const CompositionPacketPtr &p,int atlasSlots)const{
        const quint64 surfaces=quint64(p->surfaceCount)+(p->movingMask || maskScratch.texture?1:0)+(scratch.texture || compositeSource(p) || (p->transform && p->transform->geometry.warp)?1:0);
        quint64 metadata=25ull*1024*1024+80ull*1024*(1+quint64(p->filters.size()))+quint64(p->selectionAlpha.size());
        if(paged(p)){
            const auto work=workSize(p);
            const quint64 pages=quint64((p->info.document_width+work.width()-1)/work.width())*((p->info.document_height+work.height()-1)/work.height());
            // Page maps and bindings survive until their frame slot is safe.
            // The atlas and linear work surfaces are reused in command order.
            metadata+=pages*(quint64(p->nodes.size())*8192+(quint64(p->operations.size())+p->nodes.size()+2)*1024)*quint64(std::max(1,inFlightFrames));
        }
        return quint64(atlasSlots)*(65536+16384)+quint64(workSize(p).width())*workSize(p).height()*16*surfaces+
            quint64(p->pixels.width())*p->pixels.height()*(mipDisplay(p)?6:4)+metadata;
    }
    // Split immutable PSD sources across D3D11 textures. The ink renderer
    // needs a single writable render target with a matching coverage ledger.
    static constexpr int bankSize=16384;
    std::array<std::unique_ptr<QRhiTexture>,3> banks;
    bool bankFailure=false;
    int slotLimit()const{
        return rhi->backend()==QRhi::D3D11 && (bankFailure || needsInk)?bankSize:CompositionBudget::maxTiles;
    }
    bool allocateAtlas(int &slotsWanted){
        for(auto &bank:banks)bank.reset();
        if(rhi->backend()==QRhi::D3D11){
            for(int i=0;i<3 && slotsWanted>(i+1)*bankSize;++i){
                const auto size=atlasSize(std::min(bankSize,slotsWanted-(i+1)*bankSize));
                banks[i].reset(rhi->newTexture(QRhiTexture::RGBA32F,size));
                if(!banks[i]->create()){
                    bankFailure=true;
                    for(auto &bank:banks)bank.reset();
                    slotsWanted=bankSize;
                    if(requiredAtlasCapacity(packet)>bankSize)return false;
                    break;
                }
            }
        }
        atlas.reset(rhi->newTexture(QRhiTexture::RGBA32F,atlasSize(banks[0]?bankSize:slotsWanted),1,QRhiTexture::RenderTarget|QRhiTexture::UsedAsTransferSource));
        return atlas->create();
    }
    int historyAtlasCapacity(const CompositionPacketPtr &p)const{
        const int minimum=requiredAtlasCapacity(p);
        // Optional room for the other side of undo/redo. Never raise the
        // negotiated budget or displace another window's reservation.
        const quint64 budget=CompositionBudget::gpuBytes.load(),reserved=reservedTextureBytes.load();
        const auto own=counters->textureBytes.load();
        const quint64 available=budget-std::min(budget,reserved-std::min(reserved,own));
        const auto base=payloadCharge(p,0);
        auto availableSlots=available>base?(available-base)/(65536+16384):0;
        if(rhi->backend()==QRhi::D3D11)availableSlots=std::min<quint64>(availableSlots,paged(p)?slotLimit():bankSize);
        // When the full stack cannot fit, reserve a working page instead of every bank.
        const int cacheTarget=capacityTotal>CompositionBudget::maxTiles?bankSize:capacityTotal;
        const quint64 desiredSources=paged(p)?quint64(std::max(minimum,cacheTarget)):quint64(minimum)*2;
        int desired=int(std::min({desiredSources,quint64(CompositionBudget::maxTiles),availableSlots}));
        const int alignment=minimum<=256?32:256;
        desired=std::max(minimum,(desired/alignment)*alignment);
        const int full=((capacityTotal+alignment-1)/alignment)*alignment;
        if(paged(p) && full<=CompositionBudget::maxTiles && quint64(full)<=availableSlots)desired=std::max(desired,full);
        const auto extent=atlasSize(desired);const int limit=rhi->resourceLimit(QRhi::TextureSizeMax);
        return extent.width()<=limit && extent.height()<=limit?desired:minimum;
    }
    bool reserveTargets(const CompositionPacketPtr &p,int requestedCapacity=0){
        const auto atlasSlots=std::max({atlasCapacity,requiredAtlasCapacity(p),requestedCapacity});
        const auto extent=atlasSize(atlasSlots);const int limit=rhi->resourceLimit(QRhi::TextureSizeMax);
        if(atlasSlots>CompositionBudget::maxTiles || extent.width()>limit || extent.height()>limit)return fail("CPU: composition atlas extent capability");
        const quint64 charge=payloadCharge(p,atlasSlots);
        if(charge>CompositionBudget::gpuBytes.load())return fail("CPU: composition GPU payload budget");
        if(!reservation->grow(charge))return fail("CPU: composition process/in-flight GPU payload budget");
        counters->textureBytes=charge;return true;
    }
    bool prepareTargets(){
        const QSize doc(int(packet->info.document_width),int(packet->info.document_height));
        const auto pixels=packet->pixels;
        // Changing group topology can outgrow the original working surfaces.
        // Replan before reserving, including any optional history atlas space.
        const auto budget=CompositionBudget::gpuBytes.load();
        const auto used=reservedTextureBytes.load();
        const auto available=budget-std::min(budget,used-std::min(used,counters->textureBytes.load()));
        bool shrink=false;
        if(payloadCharge(packet,std::max(atlasCapacity,requiredAtlasCapacity(packet)))>available){
            const int previous=budgetEdge;
            for(int edge:{previous,1024,512,256,128,64}){
                if(previous && edge>previous)continue;
                budgetEdge=edge;capacityPacket.reset();
                const int slotsNeeded=requiredAtlasCapacity(packet);
                if(payloadCharge(packet,slotsNeeded)<=available){
                    shrink=slotsNeeded<atlasCapacity;
                    if(edge!=previous)documentSize=QSize();
                    break;
                }
            }
            if(payloadCharge(packet,requiredAtlasCapacity(packet))>available)
                return fail("CPU: minimum composition page exceeds GPU budget");
        }
        const auto work=workSize(packet);
        const int minimum=requiredAtlasCapacity(packet);
        int needed=shrink?minimum:(minimum>atlasCapacity?historyAtlasCapacity(packet):atlasCapacity);
        // A stroke can grow across pages without increasing the peak of any
        // one page. Avoid cycling the same sources on every preview update.
        if(paged(packet) && capacityTotal>needed && capacityTotal<=CompositionBudget::maxTiles){
            const int desired=historyAtlasCapacity(packet);
            if(desired>=capacityTotal){
                const int growth=std::min(slotLimit(),std::max(desired,atlasCapacity*2));
                const auto extent=atlasSize(growth);
                const int limit=rhi->resourceLimit(QRhi::TextureSizeMax);
                const auto charge=payloadCharge(packet,growth);
                if(extent.width()<=limit && extent.height()<=limit &&
                   charge<=CompositionBudget::gpuBytes.load() && reservation->grow(charge))needed=growth;
            }
        }
        // Keep the read-only banks warm when a brush starts. Only the
        // primary bank accepts new entries while the ink ledger is active.
        if(needsInk && minimum>bankSize)return fail("CPU: ink working set exceeds writable bank");
        if(needsInk && banks[0] && !paged(packet)){needed=bankSize;shrink=true;}
        if(needed!=atlasCapacity){
            if(shrink)atlasCapacity=needed;
            if(!reserveTargets(packet,needed))return false;
            passes.clear();completePasses=false;maps.clear();cache.clear();slotIds.assign(size_t(needed),0);slotUse.assign(size_t(needed),0);
            inkTarget.reset();inkPass.reset();inkLedger.reset();
            coatSlots.clear();slotCoats.clear();
            versionSlots.clear();slotVersions.assign(size_t(needed),0);
            if(!allocateAtlas(needed))return fail("CPU: composition atlas growth allocation");
            atlasCapacity=needed;
            // The display texture survives atlas growth. Paged workspaces
            // rebuild all inputs for each damaged page independently.
            if(!paged(packet))changed=QRect(QPoint(),doc);
        }
        if(packet->transform && counters->preciseTransform.load()!=1)return fail("CPU: precise transform device capability");
        if((compositeSource(packet) || (packet->transform && packet->transform->geometry.warp)) && !scratch.texture){
            if(!reserveTargets(packet) || !createTarget(scratch,QRhiTexture::RGBA32F,work))return fail("CPU: composition transform target budget/allocation");
        }
        if(packet->movingMask && !maskScratch.texture){
            if(!reserveTargets(packet) || !createTarget(maskScratch,QRhiTexture::RGBA32F,work))return fail("CPU: transformed mask allocation");
        }
        const bool topology=groupTargets.size()!=size_t(packet->surfaceCount-2);
        if(doc==documentSize && pixels==outputSize && !topology)return true;
        // Resources are owned by this render node. QRhi defers native destruction
        // as required; no cross-window texture registry participates.
        passes.clear();completePasses=false;maps.clear();axisX.reset();axisY.reset();
        if(!reserveTargets(packet))return false;
        if(doc!=documentSize || topology){
            groupTargets.clear();groupTargets.resize(size_t(packet->surfaceCount-2));
            for(auto &t:groupTargets)if(!createTarget(t,QRhiTexture::RGBA32F,work))return fail("CPU: composition group target allocation");
            changed=QRect(QPoint(),doc);
        }
        if(doc!=documentSize){
            for(auto &t:linear)t={};
            if(maskScratch.texture){maskScratch={};if(!createTarget(maskScratch,QRhiTexture::RGBA32F,work))return fail("CPU: mask resize");}
            if(scratch.texture){scratch={};if(!createTarget(scratch,QRhiTexture::RGBA32F,work))return fail("CPU: composition transform target allocation");}
            if(!createTarget(linear[0],QRhiTexture::RGBA32F,work) || !createTarget(linear[1],QRhiTexture::RGBA32F,work))return fail("CPU: composition render-target allocation");
            changed=QRect(QPoint(),doc);
        }
        display={};if(!createTarget(display,QRhiTexture::RGBA8,pixels))return fail("CPU: composition display-target allocation");
        documentSize=doc;outputSize=pixels;texture.value=display.texture.get();
        texture.setFiltering(QSGTexture::Linear);
        texture.setMipmapFiltering(texture.hasMipmaps()?QSGTexture::Linear:QSGTexture::None);
        markDirty(QSGNode::DirtyMaterial);rendered=false;
        return true;
    }
    void updateDirty(const CompositionPacketPtr &next){
        const QRect full(0,0,int(next->info.document_width),int(next->info.document_height));
        // Local preview packets share an immutable source request. A new
        // request still goes through the normal topology and tile diff.
        if(packet && paged(next) && next->region==packet->region && next->pixels==packet->pixels &&
           next->lod==packet->lod && next->info.key.request_id==packet->info.key.request_id &&
           next->info.key.document_generation==packet->info.key.document_generation &&
           next->info.key.device_epoch==packet->info.key.device_epoch &&
           next->info.key.revision==packet->info.key.revision){
            if(next->adjustment && packet->adjustment && next->adjustment->node==packet->adjustment->node &&
               !next->transform && !packet->transform){
                const auto &n=next->nodes[next->adjustment->node];
                QRectF bounds(n.offset_x,n.offset_y,n.white_width,n.white_height);
                for(quint32 i=n.first_tile;i<n.first_tile+n.tile_count;++i){
                    const auto &tile=next->tiles[int(i)];
                    bounds=bounds.united(QRectF(tile.tile_x*64.+n.offset_x,tile.tile_y*64.+n.offset_y,64,64));
                }
                const auto reach=[](const auto &a){return a->kind>=3 && a->kind<=10 ? int(a->parameters[0])+1 : 0;};
                const int margin=std::max(reach(next->adjustment),reach(packet->adjustment));
                changed=bounds.adjusted(-margin,-margin,margin,margin).intersected(QRectF(full)).toAlignedRect();
                if(!changed.isEmpty())return;
            }
            if(next->transform && packet->transform && !next->adjustment && !packet->adjustment &&
               next->transform->node==packet->transform->node && next->parts.keys()==packet->parts.keys()){
                // Include the previous footprint to erase pixels left behind.
                QRectF bounds;
                auto include=[&](double x,double y){
                    if(!std::isfinite(x)||!std::isfinite(y))bounds=QRectF(full);
                    else bounds=bounds.united(QRectF(x-3,y-3,6,6));
                };
                auto add=[&](const CompositionTransform &t){
                    if(t.geometry.warp){
                        const auto *v=reinterpret_cast<const float*>(t.vertices.constData());
                        for(qsizetype i=0;i<t.vertices.size()/16;++i)include(v[i*4],v[i*4+1]);
                    }else{
                        for(int i:{0,3,12,15})include(t.geometry.points[i*2],t.geometry.points[i*2+1]);
                    }
                };
                for(const auto *p:{packet.get(),next.get()}){
                    add(*p->transform);
                    for(const auto &part:p->parts)add(*part);
                }
                changed=bounds.intersected(QRectF(full)).toAlignedRect();
                if(!changed.isEmpty())return;
            }
        }
        if((paged(next) && packet && (next->region!=packet->region || next->pixels!=packet->pixels)) || !packet || next->info.key.document_generation!=packet->info.key.document_generation ||
           next->info.document_width!=packet->info.document_width || next->info.document_height!=packet->info.document_height ||
           !next->sameFilters(*packet) || next->ranges!=packet->ranges || next->nodes.size()!=packet->nodes.size() ||
           next->surfaceCount!=packet->surfaceCount ||
           ((!paged(next) || next->preview || packet->preview) &&
            (next->operations.size()!=packet->operations.size() || next->outputSurface!=packet->outputSurface ||
             (!next->operations.isEmpty() && std::memcmp(next->operations.constData(),packet->operations.constData(),size_t(next->operations.size())*sizeof(PaintCompositionOperation))))) ||
           next->adjustment!=packet->adjustment ||
           (next->geometrySequence!=packet->geometrySequence && (next->transform || packet->transform))){changed=full;return;}
        QRect visibilityDamage;
        for(int i=0;i<next->nodes.size();++i){
            auto a=next->nodes[i],b=packet->nodes[i];a.first_tile=a.tile_count=b.first_tile=b.tile_count=0;
            if(!std::memcmp(&a,&b,sizeof(a)))continue;
            // Translations affect the union of the previous and current
            // footprints. Other changes to complex stacks require full damage.
            const bool moved=a.offset_x!=b.offset_x || a.offset_y!=b.offset_y;
            const bool visibility=a.visible!=b.visible;
            a.offset_x=b.offset_x;a.offset_y=b.offset_y;a.visible=b.visible;
            if((!moved && !visibility) || std::memcmp(&a,&b,sizeof(a)) || a.kind!=0 ||
               next->transform || packet->transform || (visibility && (a.reserved ||
               a.mask_index<quint32(next->nodes.size()) || !next->operations.isEmpty()))){changed=full;return;}
            for(const auto *p:{next.get(),packet.get()}){
                const auto &node=p->nodes[i];
                if(node.white_width && node.white_height)visibilityDamage=visibilityDamage.united(QRect(node.offset_x,node.offset_y,int(node.white_width),int(node.white_height)).intersected(full));
                for(quint32 t=node.first_tile;t<node.first_tile+node.tile_count;++t){
                    const auto &tile=p->tiles[int(t)];
                    const qint64 x=qint64(tile.tile_x)*64+node.offset_x,y=qint64(tile.tile_y)*64+node.offset_y;
                    const qint64 x0=std::max<qint64>(0,x),y0=std::max<qint64>(0,y),x1=std::min<qint64>(full.width(),x+64),y1=std::min<qint64>(full.height(),y+64);
                    if(x0<x1 && y0<y1)visibilityDamage=visibilityDamage.united(QRect(int(x0),int(y0),int(x1-x0),int(y1-y0)));
                }
            }
        }
        // Merge the two tile streams per layer. Unmatched entries always
        // damage their own footprint, even for noncanonical tile order.
        changed=visibilityDamage;
        for(int n=0;n<next->nodes.size();++n){
            const auto &a=packet->nodes[n],&b=next->nodes[n];
            auto damage=[&](const auto &t){
                const qint64 x=qint64(t.tile_x)*64+b.offset_x,y=qint64(t.tile_y)*64+b.offset_y;
                if(x<full.width() && y<full.height() && x>-64 && y>-64)
                    changed=changed.united(full.intersected(QRect(int(x),int(y),64,64)));
            };
            auto key=[](const auto &t){return std::make_pair(quint32(t.tile_x),quint32(t.tile_y));};
            quint32 i=0,j=0;
            while(i<a.tile_count && j<b.tile_count){
                const auto &oldTile=packet->tiles[a.first_tile+i],&newTile=next->tiles[b.first_tile+j];
                if(key(oldTile)<key(newTile)){damage(oldTile);++i;}
                else if(key(newTile)<key(oldTile)){damage(newTile);++j;}
                else{
                    if(oldTile.content_id!=newTile.content_id)damage(newTile);
                    ++i;++j;
                }
            }
            while(i<a.tile_count)damage(packet->tiles[a.first_tile+i++]);
            while(j<b.tile_count)damage(next->tiles[b.first_tile+j++]);
        }
    }
    bool map(PageMap &out,const PaintCompositionNode &node,const QHash<quint64,int> &locations,QRect sourceRect={}){
        const int ox=node.offset_x,oy=node.offset_y;
        if(std::abs(qint64(ox))>1048576 || std::abs(qint64(oy))>1048576 || node.white_width>INT_MAX || node.white_height>INT_MAX)
            return fail("CPU: composition coordinate range");
        const auto floor64=[](int x){return x>=0?x/64:(x-63)/64;};
        if(sourceRect.isEmpty())sourceRect=QRect(QPoint(),documentSize);
        out.origin={floor64(sourceRect.left()-ox),floor64(sourceRect.top()-oy)};
        const int w=floor64(sourceRect.right()-ox)-out.origin.x()+1;
        const int h=floor64(sourceRect.bottom()-oy)-out.origin.y()+1;
        if(w<1 || h<1 || w>rhi->resourceLimit(QRhi::TextureSizeMax) || h>rhi->resourceLimit(QRhi::TextureSizeMax) || quint64(w)*h>CompositionBudget::viewPixels())return fail("CPU: composition transform source table budget");
        out.size={w,h};auto bytes=QByteArray(w*h*16,'\0');
        for(quint32 i=node.first_tile;i<node.first_tile+node.tile_count;++i){
            if(i>=quint32(packet->tiles.size()))return fail("CPU: composition tile range");
            const auto &tile=packet->tiles[int(i)];const int x=tile.tile_x-out.origin.x(),y=tile.tile_y-out.origin.y();
            if(x<0 || y<0 || x>=w || y>=h)continue;
            const float slot=float(locations.value(tile.content_id,-1)+1);
            std::memcpy(bytes.data()+(y*w+x)*16,&slot,4);
        }
        const bool reuse=out.texture && out.texture->pixelSize()==out.size;
        out.needsUpload=!reuse || out.bytes!=bytes;
        if(out.needsUpload)out.bytes=std::move(bytes);
        if(reuse)return true;
        out.texture.reset(rhi->newTexture(QRhiTexture::RGBA32F,out.size));if(!out.texture->create())return false;
        ++counters->pageTableCreates;return true;
    }
    QRhiGraphicsPipeline *pipeline(int kind){
        if(pipelines[size_t(kind)])return pipelines[size_t(kind)].get();
        InteractionTrace::Scope trace("composition.pipeline.create");
        auto value=std::unique_ptr<QRhiGraphicsPipeline>(rhi->newGraphicsPipeline());
        value->setFlags(QRhiGraphicsPipeline::UsesScissor);
        value->setShaderStages({{QRhiShaderStage::Vertex,kind==3?meshVertex:vertex},{QRhiShaderStage::Fragment,kind==3?warpFragment:kind==2?preciseFragment:fragment}});
        if(kind==3){
            QRhiVertexInputLayout input;input.setBindings({QRhiVertexInputBinding(48,QRhiVertexInputBinding::PerInstance)});
            input.setAttributes({QRhiVertexInputAttribute(0,0,QRhiVertexInputAttribute::Float4,0),QRhiVertexInputAttribute(0,1,QRhiVertexInputAttribute::Float4,16),QRhiVertexInputAttribute(0,2,QRhiVertexInputAttribute::Float4,32)});
            value->setVertexInputLayout(input);
        }
        value->setShaderResourceBindings(pipelineLayout.get());value->setRenderPassDescriptor(pipelinePasses[size_t(kind==1)].get());
        if(!value->create())return nullptr;
        ++counters->pipelineCreates;pipelines[size_t(kind)]=std::move(value);return pipelines[size_t(kind)].get();
    }
    bool makePass(Pass &pass,Target &target,QRhiTexture *back,QRhiTexture *a,QRhiTexture *b,QRhiTexture *c,QRhiTexture *coverage=nullptr){
        const bool selected=!packet->selectionAlpha.isEmpty() &&
            (pass.precise || (pass.sourceNode>=0 && packet->part(pass.sourceNode)));
        if(selected){
            const auto box=packet->transform->sourceBounds;
            pass.parameters.adjustmentSettings={float(box.x()),float(box.y()),float(box.width()),float(box.height())};
            pass.parameters.adjustmentMode[3]=packet->selectionAlpha.size()==1?2.f:1.f;
        }
        pass.parameters.page={pageOrigin.x(),pageOrigin.y(),workSize(packet).width(),workSize(packet).height()};
        pass.uniform.reset(rhi->newBuffer(QRhiBuffer::Dynamic,QRhiBuffer::UniformBuffer,sizeof(Parameters)));
        if(!pass.uniform->create())return false;
        ++counters->parameterBufferCreates;
        pass.bindings.reset(rhi->newShaderResourceBindings());pass.bindings->setBindings({
            QRhiShaderResourceBinding::uniformBuffer(0,QRhiShaderResourceBinding::VertexStage|QRhiShaderResourceBinding::FragmentStage,pass.uniform.get()),
            QRhiShaderResourceBinding::sampledTexture(1,QRhiShaderResourceBinding::FragmentStage,back,sampler.get()),
            QRhiShaderResourceBinding::sampledTexture(2,QRhiShaderResourceBinding::FragmentStage,a,sampler.get()),
            QRhiShaderResourceBinding::sampledTexture(3,QRhiShaderResourceBinding::FragmentStage,b,sampler.get()),
            QRhiShaderResourceBinding::sampledTexture(4,QRhiShaderResourceBinding::FragmentStage,c,sampler.get()),
            QRhiShaderResourceBinding::sampledTexture(5,QRhiShaderResourceBinding::FragmentStage,coverage?coverage:c,sampler.get()),
            QRhiShaderResourceBinding::sampledTexture(6,QRhiShaderResourceBinding::FragmentStage,pass.filterTexture?pass.filterTexture:selected && selectionTexture?selectionTexture.get():adjustmentLut.get(),sampler.get()),
            QRhiShaderResourceBinding::sampledTexture(7,QRhiShaderResourceBinding::FragmentStage,
                selected?maps[size_t(packet->transform->node)].texture.get():c,sampler.get()),
            QRhiShaderResourceBinding::sampledTexture(8,QRhiShaderResourceBinding::FragmentStage,banks[0]?banks[0].get():a,sampler.get()),
            QRhiShaderResourceBinding::sampledTexture(9,QRhiShaderResourceBinding::FragmentStage,banks[1]?banks[1].get():a,sampler.get()),
            QRhiShaderResourceBinding::sampledTexture(10,QRhiShaderResourceBinding::FragmentStage,banks[2]?banks[2].get():a,sampler.get())});
        if(!pass.bindings->create())return false;
        ++counters->bindingCreates;
        pass.pipeline=pipeline(pass.mesh?3:pass.precise?2:target.texture->format()==QRhiTexture::RGBA8?1:0);
        return pass.pipeline!=nullptr;
    }
    std::unique_ptr<QRhiTexture> axis(int count,double start,double span,int limit,QByteArray &bytes){
        bytes=QByteArray(count*16,'\0');
        for(int i=0;i<count;++i){const double p=start+(double(i)+.5)*span/count;const float value=p<0 || p>=limit?-1.f:float(std::floor(p));std::memcpy(bytes.data()+i*16,&value,4);}
        std::unique_ptr<QRhiTexture> result(rhi->newTexture(QRhiTexture::RGBA32F,{count,1}));
        if(!result->create())return {};++counters->axisCreates;return result;
    }
    static void transformParameters(Parameters &p,const CompositionTransform &t){
        const auto b=t.sourceBounds;
        p.transformBounds={float(b.x()),float(b.y()),float(b.width()),float(b.height())};
        p.transformInfo={1,float(t.geometry.warp),float(t.geometry.interpolation==5?(t.scale<1?4:3):t.geometry.interpolation),0};
        p.inverse0={t.display.inverse[0],t.display.inverse[1],t.display.inverse[2],0};
        p.inverse1={t.display.inverse[3],t.display.inverse[4],t.display.inverse[5],0};
        p.inverse2={t.display.inverse[6],t.display.inverse[7],t.display.inverse[8],0};
    }
    bool reusableTransformPasses()const{
        const auto &before=renderedPacket;
        if(paged(packet) || !before || !completePasses || passes.empty() || !packet->transform || !before->transform ||
           packet->info.key.document_generation!=before->info.key.document_generation ||
           packet->info.key.device_epoch!=before->info.key.device_epoch || packet->info.key.revision!=before->info.key.revision ||
           packet->info.document_width!=before->info.document_width || packet->info.document_height!=before->info.document_height ||
           packet->region!=before->region || packet->pixels!=before->pixels || packet->lod!=before->lod ||
           packet->selectionAlpha.constData()!=before->selectionAlpha.constData() || packet->parts.keys()!=before->parts.keys() || packet->transform->node!=before->transform->node || packet->transform->sourceBounds!=before->transform->sourceBounds ||
           packet->transform->geometry.warp!=before->transform->geometry.warp ||
           !packet->sameFilters(*before) || packet->ranges!=before->ranges || packet->nodes.size()!=before->nodes.size() || packet->tiles.size()!=before->tiles.size())return false;
        // Only local transform geometry/publication may differ. A changed source, tile slot
        // dependency, viewport or pass topology takes the complete preparation
        // path. Equality is checked against the packet these live passes used.
        return (packet->nodes.isEmpty() || !std::memcmp(packet->nodes.constData(),before->nodes.constData(),size_t(packet->nodes.size())*sizeof(PaintCompositionNode))) &&
            (packet->tiles.isEmpty() || !std::memcmp(packet->tiles.constData(),before->tiles.constData(),size_t(packet->tiles.size())*sizeof(PaintCompositionTile)));
    }
    bool prepareMesh(QRhiResourceUpdateBatch *batch){
        if(!packet->transform || !packet->transform->geometry.warp)return true;
        meshRanges.clear();
        pageMesh.clear();
        quint64 bytes=0;
        auto append=[&](const CompositionTransform &t){
            const quint32 count=(t.display.columns-1)*(t.display.rows-1)*2;
            meshRanges.insert(t.node,{quint32(bytes),count});
            bytes+=quint64(count)*48;
        };
        append(*packet->transform);
        for(const auto &part:packet->parts)append(*part);
        if(bytes>quint64(INT_MAX))return fail("CPU: mesh buffer range");
        if(!meshVertices || meshVertices->size()<bytes){
            const auto charge=payloadCharge(packet,atlasCapacity)+bytes*quint64(inFlightFrames);
            if(!reservation->grow(charge))return fail("CPU: mesh buffer budget");
            meshVertices.reset(rhi->newBuffer(QRhiBuffer::Dynamic,QRhiBuffer::VertexBuffer,quint32(bytes)));
            if(!meshVertices->create())return fail("CPU: composition transform buffer allocation");
        }
        for(auto it=meshRanges.cbegin();it!=meshRanges.cend();++it){
            const auto &t=*packet->part(it.key());
            const int count=(int(t.display.columns)-1)*(int(t.display.rows)-1)*2;
            QByteArray triangles(count*48,Qt::Uninitialized);auto *out=triangles.data();
            const auto *source=reinterpret_cast<const float*>(t.vertices.constData());
            for(quint32 y=0;y+1<t.display.rows;++y)for(quint32 x=0;x+1<t.display.columns;++x){
                const quint32 a=y*t.display.columns+x,b=a+1,c=a+t.display.columns,d=c+1;
                for(const auto indices:std::array<std::array<quint32,3>,2>{{{a,b,d},{a,d,c}}}){
                    for(auto index:indices){std::memcpy(out,source+index*4,16);out+=16;}
                }
            }
            // Keep triangle order for folds. Each page gets a single contiguous
            // slice of the vertex buffer, including any boundary triangles.
            if(paged(packet)){
                const auto work=workSize(packet);
                const int nx=(documentSize.width()+work.width()-1)/work.width();
                const int ny=(documentSize.height()+work.height()-1)/work.height();
                auto &ranges=pageMesh[it.key()];
                ranges.resize(nx*ny);
                const auto *v=reinterpret_cast<const float*>(triangles.constData());
                for(int i=0;i<count;++i,v+=12){
                    const auto page=[](float pos,int size,int limit){
                        return int(std::clamp(std::floor(double(pos)/size),0.,double(limit-1)));
                    };
                    const int x0=page(std::min({v[0],v[4],v[8]})-1,work.width(),nx);
                    const int x1=page(std::max({v[0],v[4],v[8]})+1,work.width(),nx);
                    const int y0=page(std::min({v[1],v[5],v[9]})-1,work.height(),ny);
                    const int y1=page(std::max({v[1],v[5],v[9]})+1,work.height(),ny);
                    for(int y=y0;y<=y1;++y)for(int x=x0;x<=x1;++x){
                        auto &range=ranges[y*nx+x];
                        if(!range.second)range.first=quint32(i);
                        range.second=quint32(i+1);
                    }
                }
            }
            batch->updateDynamicBuffer(meshVertices.get(),it.value().first,triangles.size(),triangles.constData());
        }
        return true;
    }
    void adjustmentParameters(Pass &pass){
        auto &p=pass.parameters;p.adjustmentSettings={};p.adjustmentMode={};
        if(packet->adjustment && !packet->adjustment->neutral && pass.sourceNode==packet->adjustment->node){
            p.adjustmentSettings=packet->adjustment->parameters;p.adjustmentMode={1,float(packet->adjustment->kind),float(1<<packet->lod),0};
        }
    }
    bool reusableAdjustmentPasses()const{
        const auto &before=renderedPacket;
        if(paged(packet) || !before || !completePasses || passes.empty() || (!packet->adjustment && !before->adjustment) || packet->transform || before->transform ||
           packet->info.key.device_epoch!=before->info.key.device_epoch || packet->info.key.document_generation!=before->info.key.document_generation ||
           packet->info.key.revision!=before->info.key.revision || packet->info.document_width!=before->info.document_width || packet->info.document_height!=before->info.document_height ||
           packet->region!=before->region || packet->pixels!=before->pixels || packet->lod!=before->lod ||
           packet->surfaceCount!=before->surfaceCount || packet->outputSurface!=before->outputSurface || packet->operations.size()!=before->operations.size() ||
           !packet->sameFilters(*before) || packet->ranges!=before->ranges || packet->nodes.size()!=before->nodes.size() || packet->tiles.size()!=before->tiles.size())return false;
        return (packet->operations.isEmpty() || !std::memcmp(packet->operations.constData(),before->operations.constData(),size_t(packet->operations.size())*sizeof(PaintCompositionOperation))) &&
            (packet->nodes.isEmpty() || !std::memcmp(packet->nodes.constData(),before->nodes.constData(),size_t(packet->nodes.size())*sizeof(PaintCompositionNode))) &&
            (packet->tiles.isEmpty() || !std::memcmp(packet->tiles.constData(),before->tiles.constData(),size_t(packet->tiles.size())*sizeof(PaintCompositionTile)));
    }
    static bool drawsRaster(const PaintCompositionNode &n){
        return n.kind==0 && n.visible && (n.tile_count || (n.white_width && n.white_height));
    }
    bool reusablePaintingPasses()const{
        const auto &before=renderedPacket;
        if(paged(packet) || !before || !completePasses || passes.empty() || packet->transform || before->transform ||
           packet->adjustment || before->adjustment ||
           packet->info.key.device_epoch!=before->info.key.device_epoch || packet->info.key.document_generation!=before->info.key.document_generation ||
           packet->info.document_width!=before->info.document_width || packet->info.document_height!=before->info.document_height ||
           packet->region!=before->region || packet->pixels!=before->pixels || packet->lod!=before->lod ||
           packet->surfaceCount!=before->surfaceCount || packet->outputSurface!=before->outputSurface ||
           packet->operations.size()!=before->operations.size() || !packet->sameFilters(*before) || packet->ranges!=before->ranges || packet->nodes.size()!=before->nodes.size())return false;
        if(!packet->operations.isEmpty() && std::memcmp(packet->operations.constData(),before->operations.constData(),size_t(packet->operations.size())*sizeof(PaintCompositionOperation)))return false;
        for(int i=0;i<packet->nodes.size();++i){
            auto a=packet->nodes[i],b=before->nodes[i];
            if(drawsRaster(a)!=drawsRaster(b))return false;
            a.first_tile=a.tile_count=b.first_tile=b.tile_count=0;
            if(std::memcmp(&a,&b,sizeof(a)))return false;
        }
        return true;
    }
    struct FilterTexture {
        std::unique_ptr<QRhiTexture> texture;
        QByteArray data;
    };
    QHash<quint64,std::shared_ptr<FilterTexture>> filterTextures;
    bool prepareFilters(QRhiResourceUpdateBatch *batch){
        for(auto it=filterTextures.begin();it!=filterTextures.end();){
            const auto filter=packet->filters.value(it.key());
            if(!filter || filter->kind==1)it=filterTextures.erase(it);
            else ++it;
        }
        for(auto it=packet->filters.cbegin();it!=packet->filters.cend();++it){
            const auto &filter=*it.value();
            if(filter.kind==1 || filter.neutral)continue;
            if(filter.lut.size()!=4097*16)return fail("CPU: invalid adjustment layer LUT");
            auto &cached=filterTextures[it.key()];
            if(!cached){
                cached=std::make_shared<FilterTexture>();
                cached->texture.reset(rhi->newTexture(QRhiTexture::RGBA32F,{1024,5}));
                if(!cached->texture->create())return fail("CPU: adjustment layer texture allocation");
            }
            if(cached->data==filter.lut)continue;
            cached->data=filter.lut;
            QByteArray bytes=filter.lut;
            bytes.resize(1024*5*16);
            batch->uploadTexture(cached->texture.get(),QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,QRhiTextureSubresourceUploadDescription(bytes))}));
        }
        return true;
    }
    struct InkInstance {float rect[4],shape[4],pigment[4],bounds[4];};
    static constexpr int inkChunk=16384;
    bool initInk(){
        if(!inkTarget){
            inkLedger.reset(rhi->newTexture(QRhiTexture::R32F,atlas->pixelSize(),1,
                QRhiTexture::RenderTarget|QRhiTexture::UsedAsTransferSource));
            if(!inkLedger->create())return false;
            QRhiTextureRenderTargetDescription desc;
            desc.setColorAttachments({QRhiColorAttachment(atlas.get()),QRhiColorAttachment(inkLedger.get())});
            inkTarget.reset(rhi->newTextureRenderTarget(desc));
            inkTarget->setFlags(QRhiTextureRenderTarget::PreserveColorContents);
            inkPass.reset(inkTarget->newCompatibleRenderPassDescriptor());
            inkTarget->setRenderPassDescriptor(inkPass.get());
            if(!inkTarget->create())return false;
        }
        if(inkPipelines[1])return true;
        QFile vs(":/composition/ink.vert.qsb"),fs(":/composition/ink.frag.qsb");
        if(!vs.open(QIODevice::ReadOnly)||!fs.open(QIODevice::ReadOnly))return false;
        const auto v=QShader::fromSerialized(vs.readAll()),f=QShader::fromSerialized(fs.readAll());
        if(!v.isValid()||!f.isValid())return false;
        inkCoverage.reset(rhi->newTexture(QRhiTexture::R32F,{512,512}));
        previousCoat.reset(rhi->newTexture(QRhiTexture::R32F,{512,512}));
        if(!inkCoverage->create() || !previousCoat->create())return false;
        inkBindings.reset(rhi->newShaderResourceBindings());
        previousInk.reset(rhi->newTexture(QRhiTexture::RGBA32F,{512,512}));
        pressureDabs.reset(rhi->newTexture(QRhiTexture::RGBA32F,{1024,17}));
        tipMask.reset(rhi->newTexture(QRhiTexture::R8,{2048,2048}));
        tipPaper.reset(rhi->newTexture(QRhiTexture::R32F,{2048,2048}));
        if(!tipMask->create() || !tipPaper->create())return false;
        if(!previousInk->create() || !pressureDabs->create())return false;
        using B=QRhiShaderResourceBinding;
        inkBindings->setBindings({B::sampledTexture(0,B::FragmentStage,inkCoverage.get(),sampler.get()),
            B::sampledTexture(1,B::FragmentStage,previousInk.get(),sampler.get()),
            B::sampledTexture(2,B::FragmentStage,pressureDabs.get(),sampler.get()),
            B::sampledTexture(3,B::FragmentStage,previousCoat.get(),sampler.get()),
            B::sampledTexture(4,B::FragmentStage,tipMask.get(),sampler.get()),
            B::sampledTexture(5,B::FragmentStage,tipPaper.get(),sampler.get())});
        inkVertices.reset(rhi->newBuffer(QRhiBuffer::Static,QRhiBuffer::VertexBuffer,inkChunk*sizeof(InkInstance)));
        if(!inkBindings->create()||!inkVertices->create())return false;
        QRhiVertexInputLayout layout;
        layout.setBindings({QRhiVertexInputBinding(sizeof(InkInstance),QRhiVertexInputBinding::PerInstance)});
        using A=QRhiVertexInputAttribute;
        layout.setAttributes({A(0,0,A::Float4,0),A(0,1,A::Float4,16),A(0,2,A::Float4,32),A(0,3,A::Float4,48)});
        for(int i=0;i<2;++i){
            auto &p=inkPipelines[i];p.reset(rhi->newGraphicsPipeline());
            p->setShaderStages({{QRhiShaderStage::Vertex,v},{QRhiShaderStage::Fragment,f}});
            QRhiGraphicsPipeline::TargetBlend blend;blend.enable=i!=0;
            p->setTargetBlends({blend,blend});
            p->setVertexInputLayout(layout);p->setShaderResourceBindings(inkBindings.get());
            p->setRenderPassDescriptor(inkPass.get());
            if(!p->create())return false;
        }
        return true;
    }
#ifdef Q_OS_WIN
    QRhiShaderResourceBindings *sharedInk(const std::shared_ptr<const CompositionTileData> &source,int frame,quint64 &bytes){
        const auto &mat=source->material;
        if(!mat.mask && !mat.paper)return nullptr;
        auto &active=frameInk[size_t(frame)];
        // Only one native binding per frame slot. Further distinct materials
        // in this frame use the existing QRhi upload path with bounded memory.
        if(active)return sameInkResources(active->shared->lease->material,mat)?active->bindings.get():nullptr;
        if(lastInk && sameInkResources(lastInk->shared->lease->material,mat)){
            active=lastInk;
            return active->bindings.get();
        }
        if(boundMaterial && sameInkResources(boundMaterial->material,mat))return nullptr;
        if(qEnvironmentVariableIsSet("DV_DISABLE_SHARED_INK"))return nullptr;
        auto *device=static_cast<ID3D11Device*>(window->rendererInterface()->getResource(window,QSGRendererInterface::DeviceResource));
        bool created=false;
        auto view=std::make_shared<InkViews>();
        view->shared=SharedInkResource::acquire(device,source,created);
        if(!view->shared)return nullptr;
        const bool same=view->shared->producer.Get()==device;
        if(!view->mask.open(rhi,device,same,view->shared->mask,QRhiTexture::R8) ||
           !view->paper.open(rhi,device,same,view->shared->paper,QRhiTexture::R32F))return nullptr;
        using B=QRhiShaderResourceBinding;
        view->bindings.reset(rhi->newShaderResourceBindings());
        view->bindings->setBindings({
            B::sampledTexture(0,B::FragmentStage,inkCoverage.get(),sampler.get()),
            B::sampledTexture(1,B::FragmentStage,previousInk.get(),sampler.get()),
            B::sampledTexture(2,B::FragmentStage,pressureDabs.get(),sampler.get()),
            B::sampledTexture(3,B::FragmentStage,previousCoat.get(),sampler.get()),
            B::sampledTexture(4,B::FragmentStage,mat.mask?view->mask.texture.get():tipMask.get(),sampler.get()),
            B::sampledTexture(5,B::FragmentStage,mat.paper?view->paper.texture.get():tipPaper.get(),sampler.get())});
        if(!view->bindings->create())return nullptr;
        if(created){
            bytes+=quint64(mat.width)*mat.height+quint64(mat.periodX)*mat.periodY*4;
            ++counters->nativeInkUploads;
        }else if(!same)++counters->nativeInkImports;
        else ++counters->nativeInkReuses;
        active=lastInk=std::move(view);
        return active->bindings.get();
    }
#endif
    void drawInk(QRhiCommandBuffer *cb,const std::vector<InkInstance> &instances,int mode,QRhiShaderResourceBindings *ink=nullptr){
        for(size_t i=0;i<instances.size();i+=inkChunk){
            const auto n=std::min<size_t>(inkChunk,instances.size()-i);
            auto *updates=rhi->nextResourceUpdateBatch();
            updates->uploadStaticBuffer(inkVertices.get(),0,int(n*sizeof(InkInstance)),instances.data()+i);
            cb->beginPass(inkTarget.get(),Qt::transparent,{1,0},updates);
            cb->setGraphicsPipeline(inkPipelines[mode].get());
            const auto size=atlas->pixelSize();
            cb->setViewport({0,0,float(size.width()),float(size.height())});
            cb->setShaderResources(ink?ink:inkBindings.get());
            const QRhiCommandBuffer::VertexInput input(inkVertices.get(),0);
            cb->setVertexInput(0,1,&input);
            cb->draw(6,quint32(n));
            cb->endPass();
        }
    }
    bool prepare(QRhiResourceUpdateBatch *&batch,QRhiCommandBuffer *cb){
        InteractionTrace::Scope trace("composition.prepare");
        if(!prepareTargets() || !prepareFilters(batch))return false;
        if(packet->selectionAlpha.size()<=1){
            selectionTexture.reset();uploadedSelection.clear();
        }else if(uploadedSelection.constData()!=packet->selectionAlpha.constData()){
            if(!reserveTargets(packet))return false;
            selectionTexture.reset(rhi->newTexture(QRhiTexture::R32F,packet->transform->sourceBounds.size().toSize()));
            if(!selectionTexture->create())return fail("CPU: selection coverage allocation");
            uploadedSelection=packet->selectionAlpha;
            batch->uploadTexture(selectionTexture.get(),QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,QRhiTextureSubresourceUploadDescription(uploadedSelection))}));
        }
        if(packet->adjustment && !packet->adjustment->neutral && (packet->adjustment->kind==0 || packet->adjustment->kind==5 || packet->adjustment->kind>=11) && (!renderedPacket || !renderedPacket->adjustment || renderedPacket->adjustment->neutral || renderedPacket->adjustment->kind!=packet->adjustment->kind || packet->adjustment->lut!=renderedPacket->adjustment->lut)){
            QByteArray bytes=packet->adjustment->lut;
            if(bytes.size()!=4097*16)return fail("CPU: invalid adjustment LUT extent");
            bytes.resize(1024*5*16);
            batch->uploadTexture(adjustmentLut.get(),QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,QRhiTextureSubresourceUploadDescription(bytes))}));
        }
        if(reusableAdjustmentPasses()){
            for(auto &pass:passes){
                if((!packet->adjustment || pass->sourceNode!=packet->adjustment->node) &&
                   (!renderedPacket->adjustment || pass->sourceNode!=renderedPacket->adjustment->node))continue;
                adjustmentParameters(*pass);batch->updateDynamicBuffer(pass->uniform.get(),0,sizeof(Parameters),&pass->parameters);}
            ++counters->adjustmentUpdates;return true;
        }
        if(reusableTransformPasses()){
            if(packet->geometrySequence!=renderedPacket->geometrySequence){
                if(!pageSourcesReady && !prepareMesh(batch))return false;
                for(auto &pass:passes)if(pass->precise){
                    transformParameters(pass->parameters,*packet->part(pass->partIndex));
                    batch->updateDynamicBuffer(pass->uniform.get(),0,sizeof(Parameters),&pass->parameters);
                }
            }
            ++counters->geometryReuses;return true;
        }
        const bool reusePainting=reusablePaintingPasses();
        if(!pageSourcesReady || (paged(packet) && !sharedMaps)){
        if(!reusePainting){
            passes.clear();completePasses=!changed.isEmpty();
            // Node identity survives visibility/opacity changes.
            bool sameNodes=renderedPacket && !packet->transform && !renderedPacket->transform &&
                !packet->adjustment && !renderedPacket->adjustment && renderedPacket->nodes.size()==packet->nodes.size();
            if(sameNodes)for(int i=0;i<packet->nodes.size();++i)if(packet->nodes[i].layer_id!=renderedPacket->nodes[i].layer_id || packet->nodes[i].kind!=renderedPacket->nodes[i].kind){sameNodes=false;break;}
            if(!sameNodes)maps.clear();
        }
        QVector<int> needed;
        // pageSourceRect expands native damage for inverse transforms and filter halos.
        const QRect sampleRect=(packet->lod==0 &&
            outputSize==documentSize && packet->region==QRectF(QPointF(),QSizeF(documentSize)) && !changed.isEmpty())?changed:QRect(pageOrigin,workSize(packet));
        if(paged(packet) && !sharedMaps)needed=pageTiles(packet,sampleRect);
        else{needed.reserve(packet->tiles.size());for(int i=0;i<packet->tiles.size();++i)needed.append(i);}
        // When all pages fit, protect later pages from eviction by earlier
        // pages. Under memory pressure retain only the current working set.
        const bool writableOnly=needsInk && banks[0];
        const bool resident=paged(packet) && !writableOnly && capacityTotal<=atlasCapacity;
        if(!resident || !pageSourcesReady){
            ++useClock;
            if(resident)for(const auto &tile:packet->tiles){
                const auto it=cache.constFind(tile.content_id);
                if(it!=cache.cend())slotUse[size_t(it.value())]=useClock;
            }
        }
        // The atlas already indexes immutable content. Pin the working set
        // directly instead of rebuilding a second index for every page.
        if(!resident)for(int i:needed){
            const auto it=cache.constFind(packet->tiles[i].content_id);
            if(it!=cache.cend())slotUse[size_t(it.value())]=useClock;
        }
        std::vector<int> candidates;
        if(std::any_of(needed.cbegin(),needed.cend(),[&](int i){return !cache.contains(packet->tiles[i].content_id);})){
            const int writable=writableOnly?bankSize:atlasCapacity;
            candidates.reserve(size_t(writable));
            for(int slot=0;slot<writable;++slot)
                if(slotUse[size_t(slot)]!=useClock)candidates.push_back(slot);
            // Empty slots first, then least recently used sources outside this page.
            std::sort(candidates.begin(),candidates.end(),[&](int a,int b){return slotUse[size_t(a)]<slotUse[size_t(b)];});
        }
        size_t candidate=0;quint64 bytes=0,uploads=0;
        std::vector<InkInstance> clears,stamps;
        struct PressureTile {int index,slot,begin;bool continued;};
        std::vector<PressureTile> pressure;
        struct PlaneTile { int index,slot; bool resume; };
        std::vector<PlaneTile> planes;
        slotCoats.resize(slotVersions.size());
        const auto extent=atlas->pixelSize();
        const int columns=extent.width()/64;
        const int frame=rhi->currentFrameSlot();
        if(frame<0 || frame>=staging.size())return fail("CPU: composition frame slot");
        if(!pageSourcesReady)staging[frame].clear();
        if(ledgerValid.size()!=slotVersions.size())ledgerValid.assign(slotVersions.size(),false);
        for(int i:needed){
            const auto id=packet->tiles[i].content_id;if(cache.contains(id))continue;
            const auto &log=packet->data[i]->dabs;
            int next=-1,begin=-1;
            // Never overwrite a version used by another layer or page in this pass.
            for(int j=int(log.size())-1;j>=0;--j){
                const int slot=versionSlots.value(log[j].parent,-1);
                if(writableOnly && slot>=bankSize)continue;
                if(slot>=0 && std::signbit(log[j].coreRadius) && !ledgerValid[size_t(slot)])continue;
                if(slot>=0 && slotUse[size_t(slot)]!=useClock){next=slot;begin=j;break;}
            }
            const auto sequence=packet->data[i]->coatSequence;
            bool resumeCoat=false;
            if(next<0 && sequence){
                const int prior=coatSlots.value(sequence,-1);
                if(prior>=0 && slotUse[size_t(prior)]!=useClock &&
                   slotVersions[size_t(prior)]<packet->data[i]->displayVersion){
                    next=prior;
                    resumeCoat=true;
                }
            }
            const bool continued=next>=0;
            if(!continued){
                while(candidate<candidates.size() && slotUse[size_t(candidates[candidate])]==useClock)++candidate;
                if(candidate>=candidates.size())return fail("CPU: composition cache full");
                next=candidates[candidate++];
                if(!log.isEmpty() && (!log.front().parent || log.front().parent==~quint64(0)
                    || (packet->data[i]->coatBase && !std::signbit(log.front().coreRadius))))begin=0;
            }
            slotUse[size_t(next)]=useClock;
            const auto previous=slotIds[size_t(next)];if(previous)cache.remove(previous);
            cache.insert(id,next);slotIds[size_t(next)]=id;
            auto &version=slotVersions[size_t(next)];
            if(version && versionSlots.value(version,-1)==next)versionSlots.remove(version);
            version=packet->data[i]->displayVersion;
            if(version)versionSlots.insert(version,next);
            auto &oldSequence=slotCoats[size_t(next)];
            if(oldSequence && coatSlots.value(oldSequence,-1)==next)coatSlots.remove(oldSequence);
            oldSequence=0;
            ledgerValid[size_t(next)]=false;
            if(begin>=0){
                if(log.back().ink[3]<0.f){
                    ledgerValid[size_t(next)]=log.back().shape[2]<0.f;
                    pressure.push_back({i,next,begin,continued});
                    continue;
                }
                const float dx=128.f/extent.width(),dy=-128.f/extent.height();
                InkInstance inst{{-1.f+dx*(next%columns),1.f+dy*(next/columns),dx,dy},
                    {0,0,0,1},{0,0,0,0},{0,0,64,64}};
                if(!continued){
                    if(log.front().parent)std::fill_n(inst.pigment,4,1.f);
                    clears.push_back(inst);
                }else ++counters->continuedTiles;
                for(int j=begin;j<log.size();++j){
                    std::copy_n(log[j].shape,4,inst.shape);
                    std::copy_n(log[j].ink,4,inst.pigment);
                    std::copy_n(log[j].bounds,4,inst.bounds);
                    stamps.push_back(inst);
                }
                ++counters->replayTiles;
                continue;
            }
            if(packet->data[i]->plane){
                if(sequence){
                    oldSequence=sequence;
                    coatSlots.insert(sequence,next);
                }
                planes.push_back({i,next,resumeCoat});
                staging[frame].append(packet->data[i]);
                continue;
            }
            if(packet->data[i]->bytes.size()!=65536)return fail("CPU: missing brush tile recovery data");
            const int bank=banks[0]?next/bankSize:0;
            auto *destination=bank?banks[bank-1].get():atlas.get();
            const int local=next-bank*bankSize,stride=destination->pixelSize().width()/64;
            QRhiTextureSubresourceUploadDescription upload(packet->data[i]->bytes);
            upload.setDestinationTopLeft({(local%stride)*64,(local/stride)*64});
            upload.setSourceSize({64,64});
            batch->uploadTexture(destination,QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,upload)}));
            staging[frame].append(packet->data[i]);++uploads;bytes+=65536;
            // Bound each driver upload submission, including the first dense frame.
            if(uploads%128==0){cb->resourceUpdate(batch);batch=rhi->nextResourceUpdateBatch();}
        }
        if(!stamps.empty() || !planes.empty() || !pressure.empty()){
            if(!initInk())return fail("CPU: brush atlas pipeline");
            cb->resourceUpdate(batch);batch=rhi->nextResourceUpdateBatch();
            drawInk(cb,clears,0);drawInk(cb,stamps,1);
            std::vector<InkInstance> quads;
            // Snapshot only the dirty slots on-device. Each fragment integrates
            // all pending dabs in order, with no host readback between dabs.
            // One immutable brush material per batch. Hold its lease so that
            // pointer identity cannot be recycled while the textures are cached.
            for(size_t start=0,end=0;start<pressure.size();start=end){
                const auto &source=packet->data[pressure[start].index];
                const auto &mat=source->material;
                for(end=start;end<std::min(start+64,pressure.size());++end){
                    const auto &m=packet->data[pressure[end].index]->material;
                    if(!sameInkResources(m,mat))break;
                }
                quads.clear();
                auto *updates=rhi->nextResourceUpdateBatch();
                QRhiShaderResourceBindings *native=nullptr;
#ifdef Q_OS_WIN
                native=sharedInk(source,frame,bytes);
#endif
                const bool hasTexture=mat.mask || mat.paper;
                if(hasTexture && !native){
                    const auto prev=boundMaterial?boundMaterial->material:InkMaterial{};
                    auto uploadResource=[&](QRhiTexture *dest,const void *raw,int w,int h,int stride){
                        QByteArray data(static_cast<const char*>(raw),w*h*stride);
                        QRhiTextureSubresourceUploadDescription sub(data);
                        sub.setSourceSize({w,h});
                        updates->uploadTexture(dest,QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,sub)}));
                        bytes+=data.size();
                    };
                    if(mat.mask && (prev.mask!=mat.mask || prev.width!=mat.width || prev.height!=mat.height))
                        uploadResource(tipMask.get(),mat.mask,mat.width,mat.height,1);
                    if(mat.paper && (prev.paper!=mat.paper || prev.periodX!=mat.periodX || prev.periodY!=mat.periodY))
                        uploadResource(tipPaper.get(),mat.paper,mat.periodX,mat.periodY,4);
                    boundMaterial=source;
                }
                std::vector<std::array<float,8>> commands;
                const float dx=128.f/extent.width(),dy=-128.f/extent.height();
                for(size_t j=start;j<end;++j){
                    const auto [index,slot,first,resume]=pressure[j];
                    const auto &log=packet->data[index]->dabs;
                    const bool overlay=log.back().shape[2]<0.f;
                    const int startDab=first;
                    const bool carry=overlay && resume && std::signbit(log[first].coreRadius);
                    const int x=int(j-start)%8*64,y=int(j-start)/8*64;
                    const bool restoreBase=!resume && packet->data[index]->coatBase;
                    if(restoreBase){
                        auto raw=QByteArray::fromRawData(reinterpret_cast<const char*>(packet->data[index]->coatBase),65536);
                        QRhiTextureSubresourceUploadDescription base(raw);
                        base.setDestinationTopLeft({x,y});base.setSourceSize({64,64});
                        updates->uploadTexture(previousInk.get(),QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,base)}));
                        staging[frame].append(packet->data[index]);
                        bytes+=65536;
                    }else if(resume){
                        QRhiTextureCopyDescription copy;
                        copy.setSourceTopLeft({slot%columns*64,slot/columns*64});
                        copy.setDestinationTopLeft({x,y});copy.setPixelSize({64,64});
                        updates->copyTexture(previousInk.get(),atlas.get(),copy);
                        if(carry)updates->copyTexture(inkCoverage.get(),inkLedger.get(),copy);
                        ++counters->pressureContinued;
                    }
                    InkInstance q{{-1.f+dx*(slot%columns),1.f+dy*(slot/columns),dx,dy},
                        {float(x),float(y),-2.f,(resume||restoreBase)?1.f:(log.front().parent?0.f:-1.f)},{},
                        {float(commands.size()),float(log.size()-startDab),float(carry),hasTexture?2.f:float(overlay)}};
                    if(hasTexture){
                        const auto &tile=packet->tiles[index];
                        commands.push_back({float(mat.width),float(mat.height),float(mat.periodX),float(mat.periodY),
                            float(tile.tile_x)*64.f,float(tile.tile_y)*64.f,packet->data[index]->material.depth,0.f});
                        ++counters->materialTiles;
                    }
                    std::copy_n(log.back().ink,3,q.pigment);
                    q.pigment[3]=log.back().opacity;
                    quads.push_back(q);
                    for(int k=startDab;k<log.size();++k){
                        const auto &d=log[k];
                        commands.push_back({d.shape[0],d.shape[1],std::abs(d.shape[2]),d.shape[3],
                            d.bounds[0]+128*d.bounds[2],d.bounds[1]+128*d.bounds[3],-d.ink[3],std::abs(d.coreRadius)});
                        if(hasTexture)commands.push_back({d.tip[0],d.tip[1],d.tip[2],d.tip[3],0,0,0,0});
                    }
                }
                const int rows=int((commands.size()+511)/512);
                // Only a multi-row upload needs padding to the shader's row stride.
                const int width=rows==1?int(commands.size())*2:1024;
                commands.resize(rows*width/2);
                QByteArray data(reinterpret_cast<const char*>(commands.data()),rows*width*16);
                QRhiTextureSubresourceUploadDescription upload(data);
                upload.setSourceSize({width,rows});
                updates->uploadTexture(pressureDabs.get(),QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,upload)}));
                cb->resourceUpdate(updates);
                drawInk(cb,quads,0,native);
                bytes+=data.size()+quads.size()*sizeof(InkInstance);
            }
            counters->pressureTiles.fetch_add(pressure.size());
            for(size_t start=0;start<planes.size();start+=64){
                auto *updates=rhi->nextResourceUpdateBatch();
                quads.clear();
                for(size_t j=start;j<std::min(planes.size(),start+64);++j){
                    const auto [index,slot,resume]=planes[j];
                    const auto &src=*packet->data[index];
                    const int x=int(j%8)*64,y=int(j%64/8)*64;
                    if(src.coatBase){
                        if(resume){
                            QRhiTextureCopyDescription copy;
                            copy.setSourceTopLeft({slot%columns*64,slot/columns*64});
                            copy.setDestinationTopLeft({x,y});copy.setPixelSize({64,64});
                            updates->copyTexture(previousInk.get(),atlas.get(),copy);
                            updates->copyTexture(previousCoat.get(),inkLedger.get(),copy);
                            ++counters->coatContinued;
                        }else{
                            auto raw=QByteArray::fromRawData(reinterpret_cast<const char*>(src.coatBase),65536);
                            QRhiTextureSubresourceUploadDescription base(raw);
                            base.setDestinationTopLeft({x,y});base.setSourceSize({64,64});
                            updates->uploadTexture(previousInk.get(),QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,base)}));
                            bytes+=65536;
                        }
                    }
                    auto bytesView=QByteArray::fromRawData(reinterpret_cast<const char*>(src.plane),16384);
                    QRhiTextureSubresourceUploadDescription upload(bytesView);
                    upload.setDestinationTopLeft({x,y});upload.setSourceSize({64,64});
                    updates->uploadTexture(inkCoverage.get(),QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,upload)}));
                    const float dx=128.f/extent.width(),dy=-128.f/extent.height();
                    InkInstance q{{-1.f+dx*(slot%columns),1.f+dy*(slot/columns),dx,dy},
                        {float(x),float(y),-1.f,src.pigment[4]},{},{float(resume),0,64,64}};
                    std::copy_n(src.pigment,4,q.pigment);
                    quads.push_back(q);
                }
                cb->resourceUpdate(updates);
                drawInk(cb,quads,0);
            }
            counters->planeTiles.fetch_add(planes.size());
            bytes+=planes.size()*(16384+sizeof(InkInstance));
            counters->replayDabs.fetch_add(stamps.size());
            bytes+=(clears.size()+stamps.size())*sizeof(InkInstance);
        }
        if(bytes)counters->lastUploadNs=InteractionTrace::now();
        counters->uploads.fetch_add(uploads);counters->uploadBytes.fetch_add(bytes);
        maps.resize(size_t(packet->nodes.size()));
        QSet<int> referenced;
        if(!packet->operations.isEmpty()){
            for(const auto &op:packet->operations){
                referenced.insert(int(op.node_index));
                const auto mask=packet->nodes[int(op.node_index)].mask_index;
                if(mask<quint32(packet->nodes.size()))referenced.insert(int(mask));
            }
        }
        for(int i=0;i<packet->nodes.size();++i){
            if(i && !referenced.isEmpty() && !referenced.contains(i) && !packet->part(i))continue;
            // Flat empty layers have no draw call. Keep slot zero for the
            // clear/display bindings and retain mask maps for their owners.
            if(i && packet->operations.isEmpty() && packet->nodes[i].kind==0 && !drawsRaster(packet->nodes[i]))continue;
            QRect sourceRect=paged(packet) && !sharedMaps?pageSourceRect(packet,i,sampleRect):packet->part(i)?packet->part(i)->sourceBounds.toAlignedRect().adjusted(-2,-2,2,2):QRect();
            if(!packet->selectionAlpha.isEmpty() && packet->part(i))
                sourceRect=paged(packet) && !sharedMaps?sourceRect.united(QRect(pageOrigin,workSize(packet))):QRect();
            if(!map(maps[size_t(i)],packet->nodes[i],cache,sourceRect))return fail("CPU: composition page table allocation");
            if(maps[size_t(i)].needsUpload)batch->uploadTexture(maps[size_t(i)].texture.get(),QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,QRhiTextureSubresourceUploadDescription(maps[size_t(i)].bytes))}));
        }
        if(maps.empty())return fail("CPU: composition empty plan");
        }
        if(reusePainting)return true;
        if(paged(packet))passes.clear();
        if(!pageSourcesReady && !prepareMesh(batch))return false;
        if(!pageSourcesReady && (!axisX || !axisY || !renderedPacket || renderedPacket->region!=packet->region || renderedPacket->pixels!=packet->pixels)){
            QByteArray xs,ys;axisX=axis(outputSize.width(),packet->region.x(),packet->region.width(),documentSize.width(),xs);
            axisY=axis(outputSize.height(),packet->region.y(),packet->region.height(),documentSize.height(),ys);
            if(!axisX || !axisY)return fail("CPU: composition axis allocation");
            batch->uploadTexture(axisX.get(),QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,QRhiTextureSubresourceUploadDescription(xs))}));
            batch->uploadTexture(axisY.get(),QRhiTextureUploadDescription({QRhiTextureUploadEntry(0,0,QRhiTextureSubresourceUploadDescription(ys))}));
        }
        int current=0;
        // Transform once per page, before opacity, masks, clipping and group compositing.
        const int transformed=compositeSource(packet)?packet->transform->node:-1;
        auto preparePart=[&](int transformed,bool isMask){
            auto &target=isMask?maskScratch:scratch;
            const auto &node=packet->nodes[transformed];
            const auto &src=maps[size_t(transformed)];
            const bool mesh=packet->transform->geometry.warp;
            auto emitSource=[&](bool clear){
                auto pass=std::make_unique<Pass>();auto &p=pass->parameters;
                pass->partIndex=transformed;pass->output=isMask?-1:3;pass->precise=!clear;pass->mesh=mesh && !clear;
                p.dimensions={documentSize.width(),documentSize.height(),outputSize.width(),outputSize.height()};
                p.source={node.offset_x,node.offset_y,qint32(node.white_width),qint32(node.white_height)};
                p.sourceOrigin={src.origin.x(),src.origin.y(),0,0};
                p.factors={1,0,0,clear?2.f:3.f};
                transformParameters(p,*packet->part(transformed));
                if(!makePass(*pass,target,linear[0].texture.get(),atlas.get(),src.texture.get(),src.texture.get()))return false;
                batch->updateDynamicBuffer(pass->uniform.get(),0,sizeof(p),&p);
                passes.push_back(std::move(pass));return true;
            };
            if((mesh && !emitSource(true)) || !emitSource(false))return fail("CPU: transformed source allocation");
            return true;
        };
        if(!packet->operations.isEmpty()){
            if(isolation.ready && !changed.isEmpty())checkpoint(batch,true);
            // Keep a permutation of physical targets. A transparent draw can
            // inherit its backdrop without copying a page if that input dies here.
            QVector<int> physical(packet->surfaceCount);
            for(int i=0;i<physical.size();++i)physical[i]=i;
            const bool sparse=paged(packet) && !qEnvironmentVariableIsSet("DV_FULL_PAGES");
            auto deadAfter=[&](int index,quint32 slot){
                for(int j=index+1;j<packet->operations.size();++j){
                    const auto &next=packet->operations[j];
                    if(next.backdrop==slot || next.source==slot || next.reserved[1]==slot+1)return false;
                    if(next.output==slot)return true;
                }
                return slot!=quint32(packet->outputSurface);
            };
            auto emptyPage=[&](int i){
                const auto &n=packet->nodes[i];
                if(n.kind || n.white_width || packet->part(i) || packet->movingNodes.contains(i) ||
                   packet->filters.contains(n.layer_id) || (packet->adjustment && packet->adjustment->node==i))return false;
                for(quint32 j=n.first_tile;j<n.first_tile+n.tile_count;++j){
                    const auto &tile=packet->tiles[int(j)];
                    const qint64 x=qint64(tile.tile_x)*64+n.offset_x,y=qint64(tile.tile_y)*64+n.offset_y;
                    if(x<=changed.right() && y<=changed.bottom() && x+64>changed.left() && y+64>changed.top())return false;
                }
                return true;
            };
            if(!changed.isEmpty())for(int index=isolation.ready?isolation.boundary:0;index<packet->operations.size();++index){
                if(branch.ready && index==branch.begin){
                    auto restore=std::make_unique<Pass>();
                    restore->restoreBranch=physical[branch.slot];
                    passes.push_back(std::move(restore));
                    index=branch.end;
                    continue;
                }
                auto op=packet->operations[index];
                const auto &node=packet->nodes[int(op.node_index)];
                if(sparse && index>=isolation.boundary &&
                   op.kind==PAINT_COMPOSITION_DRAW_RASTER &&
                   (op.output<2)==(op.backdrop<2) && emptyPage(int(op.node_index)) && deadAfter(index,op.backdrop)){
                    physical.swapItemsAt(op.output,op.backdrop);
                    continue;
                }
                op.output=physical[op.output];
                op.backdrop=physical[op.backdrop];
                if(op.source<quint32(physical.size()))op.source=physical[op.source];
                if(op.reserved[1])op.reserved[1]=physical[op.reserved[1]-1]+1;
                const int mi=node.mask_index<quint32(packet->nodes.size())?int(node.mask_index):int(op.node_index);
                const auto &mask=packet->nodes[mi];const auto &srcMap=maps[size_t(op.node_index)],&maskMap=maps[size_t(mi)];
                auto pass=std::make_unique<Pass>();auto &p=pass->parameters;
                if(branch.texture && !branch.ready && index==branch.end)pass->saveBranch=int(op.output);
                pass->output=op.output<2?int(op.output):int(op.output)+2;
                p.dimensions={documentSize.width(),documentSize.height(),outputSize.width(),outputSize.height()};
                p.source={node.offset_x,node.offset_y,qint32(node.white_width),qint32(node.white_height)};
                p.mask={mask.offset_x,mask.offset_y,qint32(mask.white_width),qint32(mask.white_height)};
                p.sourceOrigin={srcMap.origin.x(),srcMap.origin.y(),qint32(quint32(node.reserved)),qint32(op.reserved[0])};
                p.maskOrigin={maskMap.origin.x(),maskMap.origin.y(),op.reserved[1]?1:0,0};
                float kind=0;
                if(op.kind==PAINT_COMPOSITION_CLEAR)kind=2;
                else if(op.kind==PAINT_COMPOSITION_COPY)kind=5;
                else if(op.kind==PAINT_COMPOSITION_BLEND_SURFACE)kind=6;
                else if(op.kind==PAINT_COMPOSITION_INFLUENCE)kind=7;
                else if(op.kind>=PAINT_COMPOSITION_MASKED_RASTER)kind=float(op.kind+3);
                p.factors={node.opacity*node.fill,mi!=int(op.node_index) && mask.visible?mask.opacity:0.f,0,kind};
                p.setRanges(*packet,int(op.node_index));
                const bool raster=op.kind==PAINT_COMPOSITION_HOLE_RASTER || op.kind==PAINT_COMPOSITION_DRAW_RASTER || op.kind==PAINT_COMPOSITION_MASKED_RASTER || op.kind==PAINT_COMPOSITION_CLIP_RASTER;
                if(raster)pass->sourceNode=int(op.node_index);adjustmentParameters(*pass);
                if(op.kind==PAINT_COMPOSITION_DRAW_RASTER || op.kind==PAINT_COMPOSITION_CLIP_RASTER){
                    if(const auto filter=packet->filters.value(node.layer_id)){
                        // An adjustment operates on the current stack's backdrop.
                        // Use the preserving-alpha clip pass for either topology.
                        p.factors[3]=10.f;
                        p.blendFlags[2]=1;
                        p.adjustmentMode={filter->neutral?0.f:1.f,float(filter->kind),0.f,0.f};
                        p.adjustmentSettings=filter->parameters;
                        if(auto cacheEntry=filterTextures.value(node.layer_id))
                            pass->filterTexture=cacheEntry->texture.get();
                    }
                }
                const bool useScratch=raster && packet->part(op.node_index);
                const bool useMask=mi!=int(op.node_index) && packet->part(mi) && p.factors[1]>0;
                if(useScratch && !preparePart(op.node_index,false))return false;
                if(useMask && !preparePart(mi,true))return false;
                p.maskOrigin[3]=int(useScratch)+2*int(useMask);
                auto *source=useScratch?scratch.texture.get():raster?srcMap.texture.get():surface(int(op.source)).texture.get();
                if(!makePass(*pass,surface(int(op.output)),surface(int(op.backdrop)).texture.get(),atlas.get(),source,useMask?maskScratch.texture.get():maskMap.texture.get(),op.reserved[1]?surface(int(op.reserved[1]-1)).texture.get():nullptr))return fail("CPU: composition group pipeline allocation");
                batch->updateDynamicBuffer(pass->uniform.get(),0,sizeof(p),&p);passes.push_back(std::move(pass));
            }
            current=physical[packet->outputSurface];
            pageOutput=current;
        }else{
        if(!changed.isEmpty()){
            auto clear=std::make_unique<Pass>();clear->output=0;auto &p=clear->parameters;
            p.dimensions={documentSize.width(),documentSize.height(),outputSize.width(),outputSize.height()};p.factors={0,0,0,2};
            if(!makePass(*clear,linear[0],linear[1].texture.get(),atlas.get(),maps[0].texture.get(),maps[0].texture.get()))return fail("CPU: composition clear pipeline allocation");
            batch->updateDynamicBuffer(clear->uniform.get(),0,sizeof(p),&p);passes.push_back(std::move(clear));
        }
        for(int i=0;i<packet->nodes.size();++i){
            const auto &node=packet->nodes[i];if(!drawsRaster(node))continue;
            if(changed.isEmpty()){current=1-current;continue;}
            const int mi=node.mask_index<quint32(packet->nodes.size())?int(node.mask_index):i;
            const auto &mask=packet->nodes[mi];
            const auto &srcMap=maps[size_t(i)],&maskMap=maps[size_t(mi)];
            auto pass=std::make_unique<Pass>();auto &p=pass->parameters;
            pass->output=1-current;
            p.dimensions={documentSize.width(),documentSize.height(),outputSize.width(),outputSize.height()};
            p.source={node.offset_x,node.offset_y,qint32(node.white_width),qint32(node.white_height)};
            p.mask={mask.offset_x,mask.offset_y,qint32(mask.white_width),qint32(mask.white_height)};
            p.sourceOrigin={srcMap.origin.x(),srcMap.origin.y(),qint32(quint32(node.reserved)),0};p.maskOrigin={maskMap.origin.x(),maskMap.origin.y(),0,0};
            p.factors={node.opacity*node.fill,mi!=i && mask.visible?mask.opacity:0.f,0,0};
            p.setRanges(*packet,i);
            pass->sourceNode=i;adjustmentParameters(*pass);
            const bool useScratch=transformed>=0 && packet->part(i);
            const bool useMask=mi!=i && packet->part(mi);
            if(useScratch && !preparePart(i,false))return false;
            if(useMask && !preparePart(mi,true))return false;
            p.maskOrigin[3]=int(useScratch)+2*int(useMask);
            if(transformed<0 && packet->transform && packet->transform->node==i){
                const auto &t=*packet->transform;pass->partIndex=i;pass->precise=true;transformParameters(p,t);
                if(t.geometry.warp){
                    auto clear=std::make_unique<Pass>();clear->output=3;clear->parameters=p;clear->parameters.factors[3]=2;
                    if(!makePass(*clear,scratch,linear[current].texture.get(),atlas.get(),srcMap.texture.get(),maskMap.texture.get()))return fail("CPU: composition transform clear pipeline");
                    batch->updateDynamicBuffer(clear->uniform.get(),0,sizeof(p),&clear->parameters);passes.push_back(std::move(clear));
                    p.factors[3]=3;pass->mesh=true;pass->output=3;
                    if(!makePass(*pass,scratch,linear[current].texture.get(),atlas.get(),srcMap.texture.get(),maskMap.texture.get()))return fail("CPU: composition transform mesh pipeline");
                    batch->updateDynamicBuffer(pass->uniform.get(),0,sizeof(p),&p);passes.push_back(std::move(pass));
                    pass=std::make_unique<Pass>();pass->output=1-current;pass->parameters.dimensions={documentSize.width(),documentSize.height(),outputSize.width(),outputSize.height()};pass->parameters.factors[3]=4;
                    if(!makePass(*pass,linear[1-current],linear[current].texture.get(),scratch.texture.get(),srcMap.texture.get(),maskMap.texture.get()))return fail("CPU: composition transform over pipeline");
                    batch->updateDynamicBuffer(pass->uniform.get(),0,sizeof(Parameters),&pass->parameters);passes.push_back(std::move(pass));current=1-current;continue;
                }
            }
            if(!makePass(*pass,linear[1-current],linear[current].texture.get(),atlas.get(),useScratch?scratch.texture.get():srcMap.texture.get(),useMask?maskScratch.texture.get():maskMap.texture.get()))return fail("CPU: composition pipeline allocation");
            batch->updateDynamicBuffer(pass->uniform.get(),0,sizeof(p),&p);passes.push_back(std::move(pass));current=1-current;
        }
        }
        auto pass=std::make_unique<Pass>();auto &p=pass->parameters;
        pass->output=2;
        p.dimensions={documentSize.width(),documentSize.height(),outputSize.width(),outputSize.height()};p.factors={0,0,float(1<<packet->lod),1};p.source[0]=pageSourcesReady?0:1;
        if(paged(packet))p.mask={changed.x(),changed.y(),changed.width(),changed.height()};
        if(!makePass(*pass,display,linear[current].texture.get(),axisX.get(),axisY.get(),maps[0].texture.get()))return fail("CPU: composition display pipeline allocation");
        batch->updateDynamicBuffer(pass->uniform.get(),0,sizeof(p),&p);passes.push_back(std::move(pass));return true;
    }
    // Checkpoint every live surface at the edit boundary, including the
    // parent group's backdrop and clipping coverage. Keep native RGBA32F.
    struct Isolation {
        CompositionPacketPtr source;
        std::shared_ptr<TextureReservation> budget;
        std::map<int,std::unique_ptr<QRhiTexture>> saved;
        int boundary=0;
        bool ready=false;
    } isolation;
    void dropIsolation(){
        if(isolation.budget)isolation.budget->retire(window,inFlightFrames+2,isolation.budget);
        isolation={};
    }
    // A group which starts from transparent black and exports only one
    // live surface can be reused even when the edited layer is below it.
    struct StaticBranch {
        CompositionPacketPtr source;
        std::shared_ptr<TextureReservation> budget;
        std::unique_ptr<QRhiTexture> texture;
        int begin=-1,end=-1,slot=-1;
        bool ready=false;
    } branch;
    void planBranch(bool streaming,QRect &damage){
        const auto &ops=packet->operations;
        const auto &base=branch.source;
        const bool enabled=streaming && packet->preview && packet->pixels==documentSize &&
            packet->region==QRectF(QPointF(),QSizeF(documentSize)) && ops.size()>=16 &&
            isolation.saved.empty() && !qEnvironmentVariableIsSet("DV_DISABLE_ISOLATION");
        auto affected=[&](int i){
            return packet->movingNodes.contains(i) || packet->part(i) ||
                (packet->adjustment && packet->adjustment->node==i);
        };
        auto moving=[&](int i){
            int n=int(ops[i].node_index);
            return affected(n) || affected(int(packet->nodes[n].mask_index));
        };
        if(enabled && base && base->info.key.request_id==packet->info.key.request_id &&
           base->info.key.document_generation==packet->info.key.document_generation &&
           base->info.key.device_epoch==packet->info.key.device_epoch &&
           base->info.key.revision==packet->info.key.revision && base->editSequence==packet->editSequence &&
           base->operations.constData()==ops.constData() && base->tiles.constData()==packet->tiles.constData() &&
           base->sameFilters(*packet) && base->ranges==packet->ranges && base->nodes.size()==packet->nodes.size()){
            bool valid=true;
            for(int i=branch.begin;i<=branch.end;++i){
                const int n=int(ops[i].node_index);
                if(moving(i) || std::memcmp(&base->nodes[n],&packet->nodes[n],sizeof(PaintCompositionNode))){valid=false;break;}
                const auto m=packet->nodes[n].mask_index;
                if(m<quint32(packet->nodes.size()) && std::memcmp(&base->nodes[m],&packet->nodes[m],sizeof(PaintCompositionNode))){valid=false;break;}
            }
            if(valid)return;
        }
        if(branch.budget)branch.budget->retire(window,inFlightFrames+2,branch.budget);
        branch={};
        if(!enabled)return;
        QSet<int> written;
        int start=-1;
        for(int i=0;i<ops.size();++i){
            const auto &op=ops[i];
            if(op.kind==PAINT_COMPOSITION_CLEAR){start=i;written.clear();}
            if(start<0)continue;
            const bool independent=op.kind==PAINT_COMPOSITION_CLEAR || op.kind==PAINT_COMPOSITION_MASKED_RASTER;
            const bool readsSource=!independent && op.kind!=PAINT_COMPOSITION_COPY &&
                op.kind!=PAINT_COMPOSITION_DRAW_RASTER && op.kind!=PAINT_COMPOSITION_CLIP_RASTER;
            if(moving(i) || (!independent && !written.contains(op.backdrop)) ||
               (readsSource && !written.contains(op.source)) ||
               (op.reserved[1] && !written.contains(op.reserved[1]-1))){start=-1;continue;}
            written.insert(op.output);
            if(op.kind!=PAINT_COMPOSITION_COPY || i-start<8)continue;
            auto other=written;
            other.remove(op.output);
            bool used=false;
            for(int j=i+1;j<ops.size() && !other.isEmpty();++j){
                const auto &next=ops[j];
                if(other.contains(next.backdrop) || other.contains(next.source) ||
                   (next.reserved[1] && other.contains(next.reserved[1]-1))){used=true;break;}
                other.remove(next.output);
            }
            if(used || other.contains(packet->outputSurface))continue;
            auto budget=std::make_shared<TextureReservation>();
            const quint64 bytes=quint64(documentSize.width())*documentSize.height()*16;
            if(bytes>CompositionBudget::gpuBytes.load()/4 || !budget->grow(bytes))return;
            std::unique_ptr<QRhiTexture> cachedGroup(rhi->newTexture(QRhiTexture::RGBA32F,documentSize,1,QRhiTexture::UsedAsTransferSource));
            if(!cachedGroup->create())return;
            branch={packet,std::move(budget),std::move(cachedGroup),start,i,int(op.output),false};
            damage=QRect(QPoint(),documentSize);
            return;
        }
    }
    void copyBranch(QRhiCommandBuffer *cb,int slot,bool restore){
        QRhiTextureCopyDescription copy;
        copy.setPixelSize(changed.size());
        copy.setSourceTopLeft(restore?changed.topLeft():changed.topLeft()-pageOrigin);
        copy.setDestinationTopLeft(restore?changed.topLeft()-pageOrigin:changed.topLeft());
        auto *batch=rhi->nextResourceUpdateBatch();
        auto *work=surface(slot).texture.get();
        if(restore)batch->copyTexture(work,branch.texture.get(),copy);
        else batch->copyTexture(branch.texture.get(),work,copy);
        cb->resourceUpdate(batch);
    }
    void planIsolation(bool streaming,QRect &damage){
        const auto &ops=packet->operations;
        int boundary=0;
        if(streaming && packet->preview && packet->pixels==documentSize &&
           packet->region==QRectF(QPointF(),QSizeF(documentSize)) && ops.size()>=16){
            auto affected=[&](int i){
                return packet->movingNodes.contains(i) || packet->part(i) ||
                       (packet->adjustment && packet->adjustment->node==i);
            };
            for(int i=0;i<ops.size();++i){
                const int n=int(ops[i].node_index);
                if(affected(n) || affected(int(packet->nodes[n].mask_index))){boundary=i;break;}
            }
        }
        const auto &base=isolation.source;
        if(base && boundary==isolation.boundary && packet->info.key.request_id==base->info.key.request_id &&
           packet->info.key.document_generation==base->info.key.document_generation &&
           packet->info.key.device_epoch==base->info.key.device_epoch &&
           packet->info.key.revision==base->info.key.revision &&
           packet->editSequence==base->editSequence && packet->operations.constData()==base->operations.constData() &&
           packet->tiles.constData()==base->tiles.constData() && packet->sameFilters(*base) &&
           packet->ranges==base->ranges && packet->nodes.size()==base->nodes.size()){
            if(!isolation.ready && !isolation.saved.empty())damage=QRect(QPoint(),documentSize);
            return;
        }
        dropIsolation();
        if(boundary<8 || qEnvironmentVariableIsSet("DV_DISABLE_ISOLATION"))return;
        isolation.source=packet;
        isolation.boundary=boundary;
        QSet<int> live;
        for(int i=int(ops.size())-1;i>=boundary;--i){
            const auto &op=ops[i];
            live.remove(int(op.output));
            if(op.kind==PAINT_COMPOSITION_CLEAR)continue;
            live.insert(int(op.backdrop));
            if(op.kind!=PAINT_COMPOSITION_COPY && op.kind!=PAINT_COMPOSITION_DRAW_RASTER &&
               op.kind!=PAINT_COMPOSITION_MASKED_RASTER && op.kind!=PAINT_COMPOSITION_CLIP_RASTER &&
               op.kind!=PAINT_COMPOSITION_HOLE_RASTER)live.insert(int(op.source));
            if(op.reserved[1])live.insert(int(op.reserved[1]-1));
        }
        const quint64 bytes=quint64(documentSize.width())*documentSize.height()*16*live.size();
        auto budget=std::make_shared<TextureReservation>();
        if(live.isEmpty() || bytes>CompositionBudget::gpuBytes.load()/3 || !budget->grow(bytes))return;
        for(int slot:live){
            std::unique_ptr<QRhiTexture> t(rhi->newTexture(QRhiTexture::RGBA32F,documentSize,1,QRhiTexture::UsedAsTransferSource));
            if(!t->create()){isolation.saved.clear();return;}
            isolation.saved.emplace(slot,std::move(t));
        }
        isolation.budget=std::move(budget);
        damage=QRect(QPoint(),documentSize);
    }
    void checkpoint(QRhiResourceUpdateBatch *batch,bool restore){
        QRhiTextureCopyDescription copy;
        const QRect area=changed.intersected(QRect(QPoint(),documentSize));
        copy.setPixelSize(area.size());
        copy.setSourceTopLeft(restore?area.topLeft():area.topLeft()-pageOrigin);
        copy.setDestinationTopLeft(restore?area.topLeft()-pageOrigin:area.topLeft());
        for(const auto &[index,saved]:isolation.saved){
            auto *work=surface(index).texture.get();
            if(restore)batch->copyTexture(work,saved.get(),copy);
            else batch->copyTexture(saved.get(),work,copy);
        }
    }
    void record(){
        const auto receiver=counters->readback;
        const auto readRequest=receiver?receiver->pending(*packet,readVersion):std::nullopt;
        const bool readRequested=readRequest.has_value();
        if(failed || (!dirty && !readRequest))return;
        if(qEnvironmentVariable("DRAWVERSE_COMPOSITION_FAIL")=="upload"){fail("CPU: injected composition upload failure");return;}
        if(qEnvironmentVariable("DRAWVERSE_COMPOSITION_FAIL")=="device"){fail("CPU: injected composition device epoch lost");return;}
        auto *ri=window->rendererInterface();
        if(ri->getResource(window,QSGRendererInterface::RhiResource)!=rhi || rhi->isDeviceLost()){fail("CPU: composition device epoch lost");return;}
        auto *cb=static_cast<QRhiCommandBuffer*>(ri->getResource(window,QSGRendererInterface::RhiRedirectCommandBuffer));
        if(!cb){auto *swap=static_cast<QRhiSwapChain*>(ri->getResource(window,QSGRendererInterface::RhiSwapchainResource));if(swap)cb=swap->currentFrameCommandBuffer();}
        if(!cb){fail("CPU: composition window command buffer");return;}
        InteractionTrace::Scope trace("composition.record");
        if(InteractionTrace::enabled.load())InteractionTrace::point("composition.previous_completed_gpu_ms",cb->lastCompletedGpuTime()*1000.);
        int finalLinear=packet->outputSurface;
        if(packet->operations.isEmpty())for(const auto &node:packet->nodes)if(drawsRaster(node))finalLinear=1-finalLinear;
        struct LinearCapture{QByteArray bytes;std::mutex mutex;int remaining=0;};
        std::shared_ptr<LinearCapture> capture;
        if(readRequested && paged(packet)){
            const quint64 bytes=quint64(documentSize.width())*documentSize.height()*16;
            if(bytes>CompositionBudget::memoryBytes.load()/2 || bytes>INT_MAX){fail("CPU: diagnostic linear capture memory budget");return;}
            capture=std::make_shared<LinearCapture>();capture->bytes.resize(qsizetype(bytes));
            const auto work=workSize(packet);
            capture->remaining=((documentSize.width()+work.width()-1)/work.width())*((documentSize.height()+work.height()-1)/work.height());
            dirty=true;changed=QRect(QPoint(),documentSize);
        }
        if(dirty){
        pageSourcesReady=false;
        const int frameSlot=rhi->currentFrameSlot();
        if(frameSlot<0 || frameSlot>=8)return;
#ifdef Q_OS_WIN
        frameInk[size_t(frameSlot)].reset();
#endif
        retiredPasses[size_t(frameSlot)].clear();retiredMaps[size_t(frameSlot)].clear();
        quint64 composedArea=0,composedWork=0,displayArea=0;
        QRect damage=changed;
        const auto work=workSize(packet);
        const bool streaming=paged(packet);
        // A resident stack reads the same immutable tiles on every page.
        // Share one table per node when it fits the paged metadata allowance.
        const quint64 cells=quint64((documentSize.width()+63)/64+2)*((documentSize.height()+63)/64+2);
        const quint64 pages=quint64((documentSize.width()+work.width()-1)/work.width())*
                            ((documentSize.height()+work.height()-1)/work.height());
        sharedMaps=streaming && !(needsInk && banks[0]) && capacityTotal<=atlasCapacity &&
                   cells<=pages*512 && cells<=CompositionBudget::viewPixels() &&
                   documentSize.width()/64+3<rhi->resourceLimit(QRhi::TextureSizeMax) &&
                   documentSize.height()/64+3<rhi->resourceLimit(QRhi::TextureSizeMax);
        if(sharedMaps){
            for(int i=0;i<packet->nodes.size();++i)if(const auto *part=packet->part(i)){
                if(!QRectF(QPointF(),QSizeF(documentSize)).contains(part->sourceBounds)){sharedMaps=false;break;}
            }
        }
        planIsolation(streaming,damage);
        planBranch(streaming,damage);
        for(int py=0;py<documentSize.height();py+=streaming?work.height():documentSize.height())
        for(int px=0;px<documentSize.width();px+=streaming?work.width():documentSize.width()){
        pageOrigin={px,py};
        const QRect pageRect(pageOrigin,work);
        if(streaming && !damage.intersects(pageRect))continue;
        const int block=1<<packet->lod;
        const auto visible=packet->region.toAlignedRect().adjusted(-block,-block,block,block).intersected(QRect(QPoint(),documentSize));
        if(streaming && !capture && !visible.isEmpty() && !visible.intersects(pageRect))continue;
        changed=damage;
        if(streaming){
            const int x0=(damage.left()/block)*block,y0=(damage.top()/block)*block;
            const int x1=((damage.right()+block)/block)*block,y1=((damage.bottom()+block)/block)*block;
            changed=QRect(x0,y0,x1-x0,y1-y0).intersected(pageRect).intersected(QRect(QPoint(),documentSize));
        }
        auto *batch=rhi->nextResourceUpdateBatch();
        if(!prepare(batch,cb)){
            // Discard cached table contents if the upload never reaches the GPU.
            for(auto &table:maps)table.bytes.clear();
            batch->release();return;
        }
        if(renderedPacket && packet->operations.isEmpty() && renderedPacket->operations.isEmpty() &&
           renderedPacket->info.document_width==packet->info.document_width && renderedPacket->info.document_height==packet->info.document_height &&
           !changed.isEmpty() && changed!=QRect(QPoint(),documentSize)){
            int previousLinear=renderedPacket->outputSurface;
            for(const auto &node:renderedPacket->nodes)if(drawsRaster(node))previousLinear=1-previousLinear;
            // Visibility can change ping-pong parity. The other target contains
            // an intermediate stack, not the previous final image outside damage.
            if(!streaming && previousLinear!=finalLinear)batch->copyTexture(linear[finalLinear].texture.get(),linear[previousLinear].texture.get());
        }
        cb->resourceUpdate(batch);
        for(size_t i=0;i<passes.size();++i){
            const auto &pass=*passes[i];
            if(pass.restoreBranch>=0){copyBranch(cb,pass.restoreBranch,true);continue;}
            const bool last=pass.output==2;auto &target=pass.output==-1?maskScratch:last?display:(pass.output==3?scratch:surface(pass.output<2?pass.output:pass.output-2));const auto size=last?outputSize:work;
            // Native output has a one-to-one document mapping. Preserve its
            // unchanged pixels just like the linear targets, avoiding full-image
            // colour conversion for every small brush dab (also outside the view).
            const bool native=last && rendered && renderedPacket && outputSize==documentSize && packet->lod==0 &&
                packet->region==QRectF(QPointF(),QSizeF(documentSize)) && renderedPacket->region==packet->region && renderedPacket->pixels==packet->pixels;
            auto scissor=last && !native?QRect(QPoint(),size):(streaming?changed.translated(-pageOrigin):changed);
            if(last && streaming && native){
                scissor=changed;
            }else if(last && streaming && pageSourcesReady){
                const auto r=packet->region;
                const double sx=outputSize.width()/r.width(),sy=outputSize.height()/r.height();
                const int x0=int(std::floor((changed.x()-r.x())*sx))-1,y0=int(std::floor((changed.y()-r.y())*sy))-1;
                const int x1=int(std::ceil((changed.x()+changed.width()-r.x())*sx))+1,y1=int(std::ceil((changed.y()+changed.height()-r.y())*sy))+1;
                scissor=QRect(x0,y0,x1-x0,y1-y0).intersected(QRect(QPoint(),outputSize));
            }
            if(last){const quint64 area=quint64(scissor.width())*scissor.height();displayArea+=area;counters->displayPixels.fetch_add(area);}
            if(scissor.isEmpty())continue;
            cb->beginPass(target.target.get(),Qt::transparent,{1,0});cb->setGraphicsPipeline(pass.pipeline);cb->setViewport({0,0,float(size.width()),float(size.height())});
            // QRhi scissor coordinates are bottom-left even on D3D11.
            cb->setScissor({scissor.x(),size.height()-scissor.y()-scissor.height(),scissor.width(),scissor.height()});
            cb->setShaderResources(pass.bindings.get());
            if(pass.mesh){
                const auto [offset,meshTriangleCount]=meshRanges.value(pass.partIndex);
                quint32 first=0,end=meshTriangleCount;
                if(streaming){
                    const int nx=(documentSize.width()+work.width()-1)/work.width();
                    const auto &range=pageMesh.constFind(pass.partIndex).value().at(py/work.height()*nx+px/work.width());
                    first=range.first;end=range.second;
                }
                for(quint32 start=first;start<end;start+=1024){
                    const QRhiCommandBuffer::VertexInput chunk(meshVertices.get(),offset+start*48);
                    cb->setVertexInput(0,1,&chunk);
                    cb->draw(6,std::min(1024u,end-start));
                }
            }
            else cb->draw(3);
            cb->endPass();
            if(pass.saveBranch>=0)copyBranch(cb,pass.saveBranch,false);
            if(!isolation.ready && !isolation.saved.empty() && int(i)+1==isolation.boundary){
                auto *save=rhi->nextResourceUpdateBatch();
                checkpoint(save,false);
                cb->resourceUpdate(save);
            }
        }
        if(capture){
            const auto identity=CompositionReadback::identityOf(*packet);const auto version=*readRequest;
            const auto origin=pageOrigin;const auto doc=documentSize;
            auto result=std::make_shared<QRhiReadbackResult>();
            result->completed=[result,capture,receiver,identity,version,origin,doc,work]{
                std::lock_guard lock(capture->mutex);
                const int width=std::min(work.width(),doc.width()-origin.x()),height=std::min(work.height(),doc.height()-origin.y());
                if(result->data.size()>=work.width()*work.height()*16){
                    for(int y=0;y<height;++y)std::memcpy(capture->bytes.data()+((origin.y()+y)*doc.width()+origin.x())*16,result->data.constData()+y*work.width()*16,size_t(width)*16);
                    if(--capture->remaining==0)receiver->accept(version,identity,0,std::move(capture->bytes));
                }
                auto completed=std::move(result->completed);
            };
            auto *reads=rhi->nextResourceUpdateBatch();reads->readBackTexture(QRhiReadbackDescription(linear[packet->operations.isEmpty()?finalLinear:pageOutput].texture.get()),result.get());cb->resourceUpdate(reads);
            ++counters->testReadbacks;
        }
        composedArea+=quint64(changed.width())*changed.height();composedWork+=quint64(changed.width())*changed.height()*(passes.size()-1);
        counters->passes.fetch_add(passes.size());
        if(streaming){pageSourcesReady=true;retiredPasses[size_t(frameSlot)].emplace_back(std::move(passes));if(!sharedMaps)retiredMaps[size_t(frameSlot)].emplace_back(std::move(maps));}
        }
        branch.ready=bool(branch.texture);
        isolation.ready=!isolation.saved.empty();
        if(texture.hasMipmaps() && displayArea){
            auto *mips=rhi->nextResourceUpdateBatch();
            mips->generateMips(display.texture.get());
            cb->resourceUpdate(mips);
        }
        changed=damage;
        ++counters->adoptions;counters->revision=packet->info.key.revision;
        counters->lastDirtyArea=composedArea;counters->composedPixels.fetch_add(composedWork);counters->lastDisplayArea=displayArea;
        counters->lastSubmitNs=InteractionTrace::now();counters->lastSubmitGeometry=packet->geometrySequence;
        renderedPacket=packet;dirty=false;if(!rendered){rendered=true;fallback({},packet);}
        }
        if(readRequested){
            readVersion=*readRequest;const auto identity=CompositionReadback::identityOf(*packet);const auto version=readVersion;auto *reads=rhi->nextResourceUpdateBatch();
            counters->testReadbacks.fetch_add(paged(packet)?1:2);
            for(int i=paged(packet)?1:0;i<2;++i){
                auto result=std::make_shared<QRhiReadbackResult>();
                result->completed=[result,receiver,i,identity,version]{
                    receiver->accept(version,identity,i,result->data);
                    auto completed=std::move(result->completed);
                };
                reads->readBackTexture(QRhiReadbackDescription(i?display.texture.get():linear[finalLinear].texture.get()),result.get());
            }
            cb->resourceUpdate(reads);
        }
    }
    QQuickWindow *window;
    CompositionPacketPtr packet;
    CompositionPacketPtr renderedPacket,adoptedPacket;
    std::shared_ptr<CompositionCounters> counters;
    std::function<void(QString,CompositionPacketPtr)> fallback;
    std::function<void(CompositionPacketPtr)> adoption;
    QMetaObject::Connection connection,adoptionConnection;
    QRhi *rhi=nullptr;
    int inFlightFrames=0;
    std::shared_ptr<TextureReservation> reservation;
    int pageOutput=0;
    bool dirty=true,failed=false,rendered=false,completePasses=false;
    quint64 readVersion=0;
    DirectTexture texture;
    QShader vertex,fragment,meshVertex,preciseFragment,warpFragment;
    QSize documentSize,outputSize;
    QRect changed;
    QPoint pageOrigin;
    bool pageSourcesReady=false,sharedMaps=false;

    std::array<std::vector<std::vector<std::unique_ptr<Pass>>>,8> retiredPasses;
    std::array<std::vector<std::vector<PageMap>>,8> retiredMaps;
    std::unique_ptr<QRhiSampler> sampler;
    std::unique_ptr<QRhiTexture> atlas,axisX,axisY,adjustmentLut,selectionTexture;
    std::unique_ptr<QRhiTexture> inkLedger;
    std::vector<bool> ledgerValid;
    QHash<quint64,int> coatSlots;
    std::vector<quint64> slotCoats;
    std::unique_ptr<QRhiTexture> previousCoat;
    std::unique_ptr<QRhiRenderPassDescriptor> inkPass;
    std::unique_ptr<QRhiTextureRenderTarget> inkTarget;
    std::unique_ptr<QRhiTexture> inkCoverage;
    std::unique_ptr<QRhiTexture> previousInk,pressureDabs,tipMask,tipPaper;
#ifdef Q_OS_WIN
    std::array<std::shared_ptr<InkViews>,8> frameInk;
    std::shared_ptr<InkViews> lastInk;
#endif
    std::shared_ptr<const CompositionTileData> boundMaterial;
    std::unique_ptr<QRhiShaderResourceBindings> inkBindings;
    std::unique_ptr<QRhiBuffer> inkVertices;
    std::array<std::unique_ptr<QRhiGraphicsPipeline>,2> inkPipelines;
    QByteArray uploadedSelection;
    std::array<Target,2> linear;
    std::vector<Target> groupTargets;
    Target &surface(int index){return index<2?linear[size_t(index)]:groupTargets[size_t(index-2)];}
    Target display,scratch,maskScratch;
    std::unique_ptr<QRhiBuffer> meshVertices;
    QHash<int,QPair<quint32,quint32>> meshRanges;
    QHash<int,QVector<QPair<quint32,quint32>>> pageMesh;
    std::vector<PageMap> maps;
    std::vector<std::unique_ptr<Pass>> passes;
    std::unique_ptr<QRhiShaderResourceBindings> pipelineLayout;
    std::array<std::unique_ptr<QRhiRenderPassDescriptor>,2> pipelinePasses;
    std::array<std::unique_ptr<QRhiGraphicsPipeline>,4> pipelines;
    QHash<quint64,int> cache;
    // The engine's immutable tile IDs and the display plan's lease IDs are independent.
    QHash<quint64,int> versionSlots;
    std::vector<quint64> slotVersions;
    int atlasCapacity=32;
    mutable CompositionPacketPtr capacityPacket;
    mutable bool needsInk=false;
    mutable int capacityValue=32,capacityTotal=0;
    std::vector<quint64> slotUse;quint64 useClock=0;
    std::vector<quint64> slotIds;
    QVector<QVector<std::shared_ptr<const CompositionTileData>>> staging;
};
}
#endif
int CompositionNode::textureLimit(QQuickWindow *window){
#ifdef DRAWVERSE_HAS_COMPOSITION_RHI
    auto *ri=window->rendererInterface();
    auto *rhi=static_cast<QRhi*>(ri->getResource(window,QSGRendererInterface::RhiResource));
    if(!rhi)return 0;
#ifdef Q_OS_WIN
    auto *device=ri->graphicsApi()==QSGRendererInterface::Direct3D11?static_cast<ID3D11Device*>(ri->getResource(window,QSGRendererInterface::DeviceResource)):nullptr;
        if(device && CompositionBudget::automaticGpu.load()){
            IDXGIDevice *dxgi=nullptr;IDXGIAdapter *adapter=nullptr;IDXGIAdapter3 *budgetAdapter=nullptr;
            if(SUCCEEDED(device->QueryInterface(__uuidof(IDXGIDevice),reinterpret_cast<void**>(&dxgi)))){
                if(SUCCEEDED(dxgi->GetAdapter(&adapter))){
                    DXGI_ADAPTER_DESC desc{};adapter->GetDesc(&desc);
                    quint64 limit=desc.DedicatedVideoMemory?desc.DedicatedVideoMemory:desc.SharedSystemMemory;
                    if(SUCCEEDED(adapter->QueryInterface(__uuidof(IDXGIAdapter3),reinterpret_cast<void**>(&budgetAdapter)))){
                        DXGI_QUERY_VIDEO_MEMORY_INFO info{};
                        if(SUCCEEDED(budgetAdapter->QueryVideoMemoryInfo(0,DXGI_MEMORY_SEGMENT_GROUP_LOCAL,&info)) && info.Budget)limit=info.Budget;
                        budgetAdapter->Release();
                    }
                    if(limit)CompositionBudget::gpuBytes=limit-limit/10;
                    adapter->Release();
                }
                dxgi->Release();
            }
        }
#endif
    return rhi->resourceLimit(QRhi::TextureSizeMax);
#else
    Q_UNUSED(window);return 0;
#endif
}
quint64 CompositionNode::reservedPayloadBytes(){
#ifdef DRAWVERSE_HAS_COMPOSITION_RHI
    return reservedTextureBytes.load();
#else
    return 0;
#endif
}
CompositionNode *CompositionNode::create(QQuickWindow *window,CompositionPacketPtr packet,std::shared_ptr<CompositionCounters> counters,std::function<void(QString,CompositionPacketPtr)> fallback,std::function<void(CompositionPacketPtr)> adopted){
#ifdef DRAWVERSE_HAS_COMPOSITION_RHI
    static const bool initialized=(initializeCompositionResources(),true);Q_UNUSED(initialized);
    auto *node=new RhiCompositionNode(window,std::move(packet),std::move(counters),std::move(fallback),std::move(adopted));
    if(!node->initialize()){delete node;return nullptr;}return node;
#else
    Q_UNUSED(window);Q_UNUSED(counters);Q_UNUSED(adopted);fallback(QStringLiteral("CPU: Qt 6.6+ QRhi adapter unavailable"),packet);return nullptr;
#endif
}
