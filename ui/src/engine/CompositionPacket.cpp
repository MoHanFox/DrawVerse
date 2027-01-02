#include "CompositionPacket.h"
#include <QElapsedTimer>
#if Q_BYTE_ORDER == Q_LITTLE_ENDIAN
extern "C" PaintStatus dv_qt_tile_dabs(PaintCore*,PaintSession*,const PaintCompositionKey*,uint32_t,DisplayDab*,uint32_t*,quint64*,float*,const float**,const void**,quint64*,const float**,const void**,InkMaterial*);
extern "C" void dv_qt_release_material(const void*);
extern "C" void dv_qt_release_plane(const void*);
extern "C" PaintStatus dv_qt_ink_preview(PaintCore*,PaintSession*,const PaintCompositionKey*,uint32_t,uint8_t*,uint64_t);
extern "C" PaintStatus dv_qt_pin_tile(PaintCore*,PaintSession*,const PaintCompositionKey*,uint32_t,const uint8_t**,const void**);
extern "C" void dv_qt_release_tile(const void*);
#endif
#include <QScopeGuard>
#include <algorithm>
#include <cmath>

namespace {
std::atomic<quint64> sourceBytes{0},geometryBytes{0};
constexpr quint64 geometryCharge=512*1024;
template<class T> T dto(){T value{};value.struct_size=sizeof(T);return value;}
}
CompositionTransform::~CompositionTransform(){geometryBytes.fetch_sub(geometryCharge);}
std::shared_ptr<CompositionTransform> CompositionTransform::allocate(){
    const auto geometryLimit=std::max(geometryCharge,CompositionBudget::memoryBytes.load()/8);
    auto bytes=geometryBytes.load();
    do {if(bytes>geometryLimit-geometryCharge)return {};}
    while(!geometryBytes.compare_exchange_weak(bytes,bytes+geometryCharge));
    auto undo=qScopeGuard([]{geometryBytes.fetch_sub(geometryCharge);});
    try {auto value=std::make_shared<CompositionTransform>();undo.dismiss();return value;}
    catch(const std::bad_alloc &){return {};}
}
CompositionTileData::~CompositionTileData(){
#if Q_BYTE_ORDER == Q_LITTLE_ENDIAN
    if(pixelOwner)dv_qt_release_tile(pixelOwner);
    if(material.owner)dv_qt_release_material(material.owner);
    if(coatOwner)dv_qt_release_tile(coatOwner);
    if(planeOwner)dv_qt_release_plane(planeOwner);
#endif
    sourceBytes.fetch_sub(65536);
}
std::shared_ptr<CompositionTileData> CompositionTileData::allocate(){
    auto bytes=sourceBytes.load();
    do {if(bytes+65536>CompositionBudget::transportLimit())return {};}
    while(!sourceBytes.compare_exchange_weak(bytes,bytes+65536));
    auto undo=qScopeGuard([]{sourceBytes.fetch_sub(65536);});
    try {
        auto result=std::make_shared<CompositionTileData>();undo.dismiss();
#if Q_BYTE_ORDER != Q_LITTLE_ENDIAN
        result->bytes=QByteArray(65536,Qt::Uninitialized);
#endif
        return result;
    }catch(const std::bad_alloc &){return {};}
}
CompositionReader::~CompositionReader(){reset(m_core,m_session);}
void CompositionReader::reset(PaintCore *core,PaintSession *session,bool keepSources){
    if(m_lease && core && session)paint_session_release_composition(core,session,m_lease);
    m_lease=0;m_reduced=false;m_packet.reset();if(!keepSources){m_cache.clear();m_recent.clear();}m_core=nullptr;m_session=nullptr;
    m_attemptRevision=~quint64(0);m_serial=m_epoch=m_generation=0;
}
CompositionPacketPtr CompositionReader::poll(PaintCore *core,PaintSession *session,const PaintSessionInfo &state,
                                            const CompositionViewRequest &view,QString &fallback){
    m_retryRequested=false;
    if(!view.enabled || view.generation!=state.document_generation){
        const bool retain=view.retainSources && m_epoch==view.epoch && m_generation==view.generation && view.generation==state.document_generation;
        reset(core,session,retain);
        if(retain){m_epoch=view.epoch;m_generation=view.generation;}
        fallback=QStringLiteral("CPU: disabled or active editing session");return {};
    }
    if(m_serial!=view.serial || m_epoch!=view.epoch || m_generation!=view.generation){
        // Navigation changes sampling, not immutable source content identity.
        reset(core,session,m_epoch==view.epoch && m_generation==view.generation);
        m_serial=view.serial;m_epoch=view.epoch;m_generation=view.generation;
    }
    m_core=core;m_session=session;
    if(!m_lease){
        if(qEnvironmentVariable("DRAWVERSE_COMPOSITION_FAIL")=="transport"){fallback=QStringLiteral("CPU: injected composition transport budget");return {};}
        if(m_attemptRevision==state.revision && (!m_reduced || state.stroke_active))return {};
        m_attemptRevision=state.revision;
        if(view.pixels.isEmpty() || view.region.isEmpty()){
            fallback=QStringLiteral("CPU: composition view unavailable");return {};
        }
        const auto area=quint64(state.width)*state.height;
        const auto scale=std::min(view.region.width()/view.pixels.width(),view.region.height()/view.pixels.height());
        const int lod=scale>=1?std::clamp(int(std::floor(std::log2(scale))),0,20):0;
        if(!area || lod>6 ||
           view.pixels.isEmpty() || view.pixels.width()>8192 || view.pixels.height()>8192 ||
           quint64(view.pixels.width())*view.pixels.height()>CompositionBudget::viewPixels()){
            fallback=QStringLiteral("CPU: composition extent/LOD budget");return {};
        }
        auto request=dto<PaintCompositionRequest>();request.version=1;request.features=PAINT_COMPOSITION_NORMAL|PAINT_COMPOSITION_SELF_MASK|PAINT_COMPOSITION_LINEAR_RGBA32F|PAINT_COMPOSITION_FIXED_MASK|PAINT_COMPOSITION_BLEND_MODES|PAINT_COMPOSITION_GROUPS|PAINT_COMPOSITION_DISSOLVE|PAINT_COMPOSITION_CLIPPING|PAINT_COMPOSITION_ADVANCED;
        request.viewport=dto<PaintViewport>();request.viewport.enabled=1;request.viewport.document_generation=view.generation;
        request.viewport.x=view.region.x();request.viewport.y=view.region.y();request.viewport.width=view.region.width();request.viewport.height=view.region.height();
        request.viewport.pixel_width=quint32(view.pixels.width());request.viewport.pixel_height=quint32(view.pixels.height());
        // The lease describes source tiles for the entire region. Its CPU
        // render hint is bounded independently of the native GPU output.
        if(quint64(request.viewport.pixel_width)*request.viewport.pixel_height>16777216){
            request.viewport.pixel_width=(request.viewport.pixel_width+1)/2;
            request.viewport.pixel_height=(request.viewport.pixel_height+1)/2;
        }
        auto caps=dto<PaintCompositionCapabilities>();
        if(paint_core_composition_capabilities(core,1,&caps)==PAINT_OK)
            request.features|=caps.features & (PAINT_COMPOSITION_LATEST_SNAPSHOT|PAINT_COMPOSITION_FILTERS);
        request.revision=state.revision;request.request_id=++m_next;request.device_epoch=view.epoch;
        request.max_nodes=m_maxNodes=caps.max_nodes;request.max_tiles=std::min<quint32>(CompositionBudget::planTiles,caps.max_tiles);
        request.max_pinned_bytes=std::min<quint64>(CompositionBudget::planPinLimit(),caps.max_pinned_bytes);
        request.max_metadata_bytes=std::min<quint64>(224ull*1024*1024,caps.max_metadata_bytes);
        const auto status=qEnvironmentVariable("DRAWVERSE_COMPOSITION_FAIL")=="busy"?PAINT_BUSY:paint_session_request_composition(core,session,&request,&m_lease);
        if(status==PAINT_BUSY || status==PAINT_CANCELLED){
            // A concurrent edit invalidates the requested snapshot, not GPU support.
            // Keep the current presentation and retry even at the same revision.
            m_retryRequested=true;m_attemptRevision=~quint64(0);return {};
        }
        if(status!=PAINT_OK){fallback=QStringLiteral("CPU: composition request %1").arg(status);return {};}
        m_packet=std::make_shared<CompositionPacket>();m_packet->region=view.region;m_packet->pixels=view.pixels;m_packet->lod=lod;
    }
    auto abandon=[&](PaintStatus status){
        paint_session_release_composition(core,session,m_lease);m_lease=0;m_packet.reset();
        if(status==PAINT_BUSY || status==PAINT_CANCELLED){m_retryRequested=true;m_attemptRevision=~quint64(0);return CompositionPacketPtr{};}
        fallback=QStringLiteral("CPU: composition transport %1").arg(status);
        return CompositionPacketPtr{};
    };
    if(qEnvironmentVariable("DRAWVERSE_COMPOSITION_FAIL")=="busy-read")return abandon(PAINT_BUSY);
    if(m_packet->nodes.isEmpty()){
        auto info=dto<PaintCompositionInfo>();const auto status=paint_session_composition_info(core,session,m_lease,&info);
        if(status!=PAINT_OK)return abandon(status);
        if(info.state==PAINT_COMPOSITION_PENDING)return {};
        if(info.state!=PAINT_COMPOSITION_READY)return abandon(info.status);
        if(info.node_count>m_maxNodes || info.tile_count>quint32(CompositionBudget::planTiles))return abandon(PAINT_LIMIT_EXCEEDED);
        m_packet->info=info;
        for(quint32 i=0;i<info.node_count;++i){
            auto node=dto<PaintCompositionNode>();const auto result=paint_session_composition_node(core,session,&info.key,i,&node);
            if(result!=PAINT_OK)return abandon(result);m_packet->nodes.append(node);
            if(node.reserved & PAINT_COMPOSITION_NODE_FILTER){
                if(!(info.required_features & PAINT_COMPOSITION_FILTERS))return abandon(PAINT_UNSUPPORTED);
                auto settings=std::make_unique<PaintAdjustment>();
                settings->struct_size=sizeof(PaintAdjustment);
                const auto read=paint_session_composition_filter(core,session,&info.key,i,settings.get());
                if(read!=PAINT_OK)return abandon(read);
                auto filter=std::make_shared<CompositionAdjustment>();
                filter->node=int(i);
                filter->kind=settings->kind==2?1:settings->kind<2?0:int(settings->kind);
                std::copy_n(settings->parameters,4,filter->parameters.begin());
                if(filter->kind!=1)
                    filter->lut=QByteArray(reinterpret_cast<const char*>(settings->lut),sizeof(settings->lut));
                filter->neutral=filter->kind>=11 && filter->parameters[0]==0;
                m_packet->filters.insert(node.layer_id,std::move(filter));
            }
            if(info.required_features & PAINT_COMPOSITION_ADVANCED){
                std::array<quint32,9> words{};
                const auto read=paint_session_composition_ranges(core,session,&info.key,i,words.data());
                if(read!=PAINT_OK)return abandon(read);
                m_packet->ranges.append(words);
            }
        }
        if(info.required_features & (PAINT_COMPOSITION_FILTERS|PAINT_COMPOSITION_GROUPS|PAINT_COMPOSITION_DISSOLVE|PAINT_COMPOSITION_CLIPPING)){
            const auto count=info.reserved[0],surfaces=info.reserved[1]>>32;const auto output=quint32(info.reserved[1]);
            const bool advanced=info.required_features & PAINT_COMPOSITION_ADVANCED;
            if(!count || count>quint64(info.node_count)*(advanced || (info.required_features & PAINT_COMPOSITION_CLIPPING)?16:4)+1 || surfaces<2 || surfaces>quint64(advanced || (info.required_features & PAINT_COMPOSITION_CLIPPING)?85:34) || output>1)return abandon(PAINT_LIMIT_EXCEEDED);
            m_packet->surfaceCount=int(surfaces);m_packet->outputSurface=int(output);
            QVector<bool> initialized(int(surfaces),false);
            for(quint32 i=0;i<quint32(count);++i){
                auto op=dto<PaintCompositionOperation>();const auto result=paint_session_composition_operation(core,session,&info.key,i,&op);
                if(result!=PAINT_OK)return abandon(result);
                if(op.kind>quint32(advanced?PAINT_COMPOSITION_PUNCH:PAINT_COMPOSITION_APPLY_PREPARED) || op.node_index>=info.node_count || op.output>=surfaces ||
                   op.source>=surfaces || op.backdrop>=surfaces ||
                   (op.reserved[0] && !(info.required_features & PAINT_COMPOSITION_DISSOLVE)) ||
                   (op.kind>=PAINT_COMPOSITION_MASKED_RASTER && op.kind<=PAINT_COMPOSITION_APPLY_PREPARED && !(info.required_features & PAINT_COMPOSITION_CLIPPING)))return abandon(PAINT_UNSUPPORTED);
                const bool readsBack=op.kind!=PAINT_COMPOSITION_CLEAR && op.kind!=PAINT_COMPOSITION_MASKED_RASTER && op.kind!=PAINT_COMPOSITION_MASK_SURFACE;
                const bool readsSource=op.kind>=PAINT_COMPOSITION_HOLE_SURFACE || op.kind==PAINT_COMPOSITION_BLEND_SURFACE || op.kind==PAINT_COMPOSITION_INFLUENCE ||
                    op.kind==PAINT_COMPOSITION_MASK_SURFACE || op.kind==PAINT_COMPOSITION_CLIP_SURFACE ||
                    op.kind==PAINT_COMPOSITION_CLIP_INFLUENCE || op.kind==PAINT_COMPOSITION_APPLY_PREPARED;
                if(readsBack && (!initialized[int(op.backdrop)] || op.output==op.backdrop))return abandon(PAINT_UNSUPPORTED);
                if(readsSource && (!initialized[int(op.source)] || op.output==op.source))return abandon(PAINT_UNSUPPORTED);
                if(op.reserved[1]){
                    const auto coverage=op.reserved[1]-1;
                    const bool entry=advanced && (op.kind==PAINT_COMPOSITION_DRAW_RASTER || op.kind==PAINT_COMPOSITION_BLEND_SURFACE || op.kind==PAINT_COMPOSITION_APPLY_PREPARED);
                    if((!entry && !(info.required_features & PAINT_COMPOSITION_CLIPPING)) || coverage>=surfaces || !initialized[int(coverage)] || coverage==op.output ||
                       (!entry && op.kind!=PAINT_COMPOSITION_CLIP_RASTER && op.kind!=PAINT_COMPOSITION_CLIP_SURFACE && op.kind!=PAINT_COMPOSITION_CLIP_INFLUENCE))return abandon(PAINT_UNSUPPORTED);
                }
                const auto kind=m_packet->nodes[int(op.node_index)].kind;
                if(((op.kind==PAINT_COMPOSITION_DRAW_RASTER || op.kind==PAINT_COMPOSITION_MASKED_RASTER || op.kind==PAINT_COMPOSITION_CLIP_RASTER) && kind!=PAINT_COMPOSITION_RASTER) ||
                   ((op.kind==PAINT_COMPOSITION_BLEND_SURFACE || op.kind==PAINT_COMPOSITION_INFLUENCE || op.kind==PAINT_COMPOSITION_MASK_SURFACE || op.kind==PAINT_COMPOSITION_CLIP_SURFACE || op.kind==PAINT_COMPOSITION_CLIP_INFLUENCE) && kind!=PAINT_COMPOSITION_GROUP) ||
                   (op.kind==PAINT_COMPOSITION_APPLY_PREPARED && kind==PAINT_COMPOSITION_MASK))return abandon(PAINT_UNSUPPORTED);
                initialized[int(op.output)]=true;m_packet->operations.append(op);
            }
            if(!initialized[int(output)])return abandon(PAINT_UNSUPPORTED);
        }else if(info.reserved[0] || info.reserved[1])return abandon(PAINT_UNSUPPORTED);
        if(m_cache.size()>std::max<qsizetype>(2048,qsizetype(info.tile_count)*3)){
            for(auto it=m_cache.begin();it!=m_cache.end();)if(it.value().expired())it=m_cache.erase(it);else ++it;
        }
        if(qEnvironmentVariableIsSet("DV_CPU_INK_PREVIEW") && (state.stroke_active || m_reduced) && m_packet->lod>=2 && info.node_count && info.tile_count &&
           !qEnvironmentVariableIsSet("DRAWVERSE_CPU_DISPLAY_REFERENCE") &&
           !(info.required_features & PAINT_COMPOSITION_ADVANCED)){
            const int block=1<<m_packet->lod;
            const int w=(info.document_width+block-1)/block,h=(info.document_height+block-1)/block;
            // The Rust preview validates the entire immutable stack before compositing.
            if(quint64(w)*h<=4194304){
                QImage image(w,h,QImage::Format_RGBA8888_Premultiplied);
                if(!image.isNull() && dv_qt_ink_preview(core,session,&info.key,block,image.bits(),image.sizeInBytes())==PAINT_OK){
                    m_ink={std::move(image),info.key.document_generation,info.key.revision,block};
                    if(state.stroke_active){
                        m_reduced=true;m_attemptRevision=info.key.revision;
                        paint_session_release_composition(core,session,m_lease);m_lease=0;m_packet.reset();
                        fallback.clear();return {};
                    }
                    // Deliver the last dab immediately, then resume full transport
                    // from this exact lease for editing, picking and export.
                }
            }
        }
        m_reduced=false;
        m_packet->tiles.resize(info.tile_count);
        for(quint32 i=0;i<info.tile_count;){
            const auto count=std::min<quint32>(4096,info.tile_count-i);
            const auto result=paint_session_composition_tiles(core,session,&info.key,i,count,sizeof(PaintCompositionTile),m_packet->tiles.data()+i);
            if(result!=PAINT_OK)return abandon(result);
            i+=count;
        }
        m_packet->data.reserve(info.tile_count);
        if(!m_ink.image.isNull()){fallback.clear();return {};}
    }
    QElapsedTimer elapsed;elapsed.start();int reads=0;
#if Q_BYTE_ORDER == Q_LITTLE_ENDIAN
    const bool replay=!qEnvironmentVariableIsSet("DV_CPU_INK_PREVIEW") &&
        !qEnvironmentVariableIsSet("DRAWVERSE_CPU_DISPLAY_REFERENCE");
    const bool verify=qEnvironmentVariableIsSet("DV_VERIFY_GPU_INK");
#endif
    while(m_packet->data.size()<m_packet->tiles.size()){
        const auto index=m_packet->data.size();const auto identity=m_packet->tiles[index].content_id;
        const auto &tile=m_packet->tiles.at(index);
        if(tile.required_bytes!=65536 || tile.format!=4)return abandon(PAINT_UNSUPPORTED);
        const auto *prev=m_recent.isEmpty()?nullptr:m_recent.constLast().get();
        auto data=prev && index<prev->tiles.size() && prev->tiles[index].content_id==identity
            ?prev->data[index]:m_cache.value(identity).lock();
        if(!data){
            auto mutableData=CompositionTileData::allocate();
            if(!mutableData){m_recent.clear();mutableData=CompositionTileData::allocate();}
            if(!mutableData)return abandon(PAINT_LIMIT_EXCEEDED);
#if Q_BYTE_ORDER == Q_LITTLE_ENDIAN
            if(replay){
                DisplayDab log[64];uint32_t count=0;
                const auto result=dv_qt_tile_dabs(core,session,&m_packet->info.key,quint32(index),log,&count,
                    &mutableData->displayVersion,mutableData->pigment,&mutableData->plane,&mutableData->planeOwner,
                    &mutableData->coatSequence,&mutableData->coatBase,&mutableData->coatOwner,&mutableData->material);
                if(result!=PAINT_OK)return abandon(result);
                if(count)mutableData->dabs=QVector<DisplayDab>(log,log+count);
            }
            const auto &log=mutableData->dabs;
            // A complete log can rebuild an evicted slot without mapping RGBA.
            const bool complete=!log.isEmpty() && (!log.first().parent || log.first().parent==~quint64(0) || (mutableData->coatBase && !std::signbit(log.first().coreRadius)));
            if(verify || (!complete && !mutableData->plane)){
                const uint8_t *pixels=nullptr;
                const auto status=dv_qt_pin_tile(core,session,&m_packet->info.key,quint32(index),&pixels,&mutableData->pixelOwner);
                if(status!=PAINT_OK)return abandon(status);
                mutableData->bytes=QByteArray::fromRawData(reinterpret_cast<const char*>(pixels),65536);
            }
#else
            uint64_t required=0;
            const auto status=paint_session_read_composition_tile(core,session,&m_packet->info.key,quint32(index),
                reinterpret_cast<uint8_t*>(mutableData->bytes.data()),65536,&required);
            if(status!=PAINT_OK)return abandon(status);
            if(required!=65536)return abandon(PAINT_INTERNAL_ERROR);
#endif
            if(!mutableData->bytes.isEmpty()){++m_packet->transportReadTiles;++reads;}
            data=std::move(mutableData);
            // Keep weak identities for both bounded plans while reading a replacement.
            if(m_cache.size()>=CompositionBudget::planTiles*2)m_cache.erase(m_cache.begin());
            m_cache.insert(identity,data);
        }
        m_packet->data.append(std::move(data));
        if((!state.stroke_active && reads>=128) || elapsed.elapsed()>=4)return {};
    }
    m_attemptRevision=m_packet->info.key.revision;
    auto result=CompositionPacketPtr(std::move(m_packet));paint_session_release_composition(core,session,m_lease);m_lease=0;
    // Preserve both sides of a recent history transition. Allocation accounting
    // remains process-wide; optional retention yields before rejecting a read.
    if(!m_recent.isEmpty() && m_recent.last()->info.key.revision==result->info.key.revision)
        m_recent.last()=result;
    else m_recent.append(result);
    while(m_recent.size()>2)m_recent.removeFirst();
    fallback.clear();return result;
}
