#pragma once
#include <QSet>
#include <utility>
#include <QImage>
#include <QMap>
#include "paint_api.h"
#include <QByteArray>
#include <QHash>
#include <QRectF>
#include <QSize>
#include <QString>
#include <QVector>
#include <atomic>
#include <algorithm>
#include <array>
#include <memory>
#include <mutex>
#include <optional>

// Process-wide payload policy, configured before workers start; hard capability limits remain.
struct CompositionBudget {
    inline static std::atomic<quint64> memoryBytes{2048ull*1024*1024};
    inline static std::atomic<quint64> cacheBytes{256ull*1024*1024};
    inline static std::atomic<quint64> gpuBytes{1024ull*1024*1024};
    inline static std::atomic<quint64> gpuReservedBytes{0};
    inline static std::atomic<bool> automaticGpu{true};
    // CPU page caching and immutable GPU source transport have different lifetimes.
    // The source pool includes the displayed, replacement and in-flight packets.
    static constexpr int maxTiles=65536; // simultaneous GPU atlas slots
    static constexpr int planTiles=196608; // paged source references
    static quint64 transportLimit(){return memoryBytes.load()*3/4;}
    // CPU source leases may exceed GPU residency: the render node pages them.
    static quint64 planPinLimit(){return std::min(transportLimit(),quint64(planTiles)*65536);}
    static quint64 cpuViewPixels(){return std::min<quint64>(16777216,(memoryBytes.load()-std::min(cacheBytes.load(),memoryBytes.load()/2))/64);}
    static quint64 viewPixels(){return std::min<quint64>(33554432,gpuBytes.load()/8);}
};

// Supported window backends decide capability separately. An explicit override
// remains available for CPU reference/recovery; tests may change it per case.
inline bool compositionDisplayRequested(){
    return !qEnvironmentVariableIsSet("DRAWVERSE_GPU_COMPOSITION") ||
        qEnvironmentVariableIntValue("DRAWVERSE_GPU_COMPOSITION")==1;
}

// Immutable CPU transport only. No QObject, document mutation, or GPU handle.
struct DisplayDab {
    quint64 parent;
    float shape[4],ink[4],bounds[4],tip[4],coreRadius,opacity;
};
static_assert(sizeof(DisplayDab)==80);
struct InkMaterial {
    const quint8 *mask=nullptr;
    const float *paper=nullptr;
    const void *owner=nullptr;
    quint32 width=0,height=0,periodX=0,periodY=0;
    float depth=0;
};
struct CompositionTileData {
    InkMaterial material;
    quint64 displayVersion=0;
    QVector<DisplayDab> dabs;
    float pigment[5]{};
    quint64 coatSequence=0;
    const float *coatBase=nullptr;
    const void *coatOwner=nullptr;
    const float *plane=nullptr;
    const void *planeOwner=nullptr;
    QByteArray bytes;
    const void *pixelOwner=nullptr;
    CompositionTileData()=default;
    CompositionTileData(const CompositionTileData &)=delete;
    CompositionTileData &operator=(const CompositionTileData &)=delete;
    ~CompositionTileData();
    static std::shared_ptr<CompositionTileData> allocate();
};
struct CompositionTransform {
    ~CompositionTransform();
    static std::shared_ptr<CompositionTransform> allocate();
    PaintTransform geometry{};
    PaintTransformDisplayGeometry display{};
    QByteArray vertices; // maximum 145*145*16 bytes, produced by the pure Rust helper
    QRectF sourceBounds;
    int node=-1;
    double scale=1;
    PaintTransform input{}; // original controls before per-layer mapping
};
struct CompositionAdjustment {
    int node=-1,kind=0;
    bool neutral=false;
    std::array<float,4> parameters{};
    QByteArray lut; // 4097 RGBA32F entries, immutable CPU transport
};
struct CompositionPacket {
    QMap<int,std::shared_ptr<const CompositionTransform>> parts;
    bool movingMask=false;
    QByteArray selectionAlpha; // R32F, local to the initial transform bounds
    const CompositionTransform *part(int i) const {
        if(transform && transform->node==i)return transform.get();
        return parts.value(i).get();
    }
    PaintCompositionInfo info{};
    quint64 transportReadTiles=0;
    QHash<quint64,std::shared_ptr<CompositionAdjustment>> filters;
    bool sameFilters(const CompositionPacket &other) const {
        if(filters.size()!=other.filters.size())return false;
        for(auto it=filters.cbegin();it!=filters.cend();++it){
            const auto &a=it.value();
            const auto b=other.filters.value(it.key());
            if(a!=b && (!b || a->kind!=b->kind || a->neutral!=b->neutral ||
                        a->parameters!=b->parameters || a->lut!=b->lut))return false;
        }
        return true;
    }
    QVector<PaintCompositionNode> nodes;
    QVector<std::array<quint32,9>> ranges;
    QVector<PaintCompositionOperation> operations;
    int surfaceCount=2,outputSurface=0;
    QVector<PaintCompositionTile> tiles;
    QVector<std::shared_ptr<const CompositionTileData>> data;
    QRectF region;
    QSize pixels;
    int lod=0;
    // Local display geometry is independent of the authoritative source key.
    quint64 geometrySequence=0,editSequence=0;
    QPoint presentationDelta;
    bool preview=false;
    QSet<int> movingNodes;
    std::shared_ptr<const CompositionTransform> transform;
    std::shared_ptr<const CompositionAdjustment> adjustment;
};
using CompositionPacketPtr=std::shared_ptr<const CompositionPacket>;
struct CompositionViewRequest {
    quint64 serial=0,epoch=0,generation=0;
    QRectF region;
    QSize pixels;
    bool enabled=false,retainSources=false;
};
// Correctness-only observer. A result belongs to one explicit immutable
// packet and request version; normal presentation never creates this observer.
struct CompositionReadback {
    struct Identity {
        quint64 epoch,generation,revision,request,lease,publication,geometry;
        quint32 view;
        QRectF region;
        QSize pixels;
        bool operator==(const Identity &)const=default;
    };
    static Identity identityOf(const CompositionPacket &p){
        const auto &k=p.info.key;
        return {k.device_epoch,k.document_generation,k.revision,k.request_id,k.lease_id,k.publication,p.geometrySequence,k.view_id,p.region,p.pixels};
    }
    void request(const CompositionPacket &packet){
        std::lock_guard lock(mutex);target=identityOf(packet);received=0;linear.clear();display.clear();completed=0;
        geometry=packet.geometrySequence;++version;
    }
    std::optional<quint64> pending(const CompositionPacket &packet,quint64 last){
        std::lock_guard lock(mutex);const auto v=version.load();
        if(!v || v==last || completed.load()==2 || !(target==identityOf(packet)))return {};
        return v;
    }
    bool accept(quint64 v,const Identity &identity,int output,QByteArray data){
        std::lock_guard lock(mutex);
        if(v!=version.load() || !(target==identity) || output<0 || output>1 || (received&(1<<output)))return false;
        (output?display:linear)=std::move(data);received|=1<<output;++completed;return true;
    }
    std::mutex mutex;
    QByteArray linear,display;
    std::atomic<int> completed{0};
    std::atomic<quint64> version{0},geometry{0};
private:
    Identity target{};
    int received=0;
};
struct CompositionCounters {
    std::atomic<quint64> nativeInkUploads{0},nativeInkImports{0},nativeInkReuses{0};
    std::atomic<quint64> replayTiles{0},continuedTiles{0},replayDabs{0},planeTiles{0},coatContinued{0},materialTiles{0};
    std::atomic<quint64> pressureTiles{0},pressureContinued{0};
    std::atomic<quint64> uploads{0},uploadBytes{0},passes{0},adoptions{0},revision{0},epoch{0},request{0},textureBytes{0};
    std::atomic<int> failures{0};
    std::atomic<int> testReadbacks{0};
    std::atomic<quint64> composedPixels{0},lastDirtyArea{0},displayPixels{0},lastDisplayArea{0};
    std::atomic<quint64> nodeRevision{0},nodeRequest{0},nodeGeometry{0},nodeEpoch{0};
    std::atomic<quint64> handoffRevision{0};
    std::atomic<int> preciseTransform{0},maxTextureEdge{0};
    std::atomic<qint64> lastUploadNs{0},lastSubmitNs{0};
    std::atomic<quint64> lastSubmitGeometry{0};
    std::atomic<quint64> pipelineCreates{0},adjustmentUpdates{0};
    std::atomic<quint64> geometryReuses{0},pageTableCreates{0},axisCreates{0},parameterBufferCreates{0},bindingCreates{0};
    // Set before attaching the Canvas in correctness tests only. Normal null.
    std::shared_ptr<CompositionReadback> readback;
};

// BackendWorker owns this reader. Each poll has bounded work; cold IO never
// runs in the GUI/render thread. A held lease keeps its source immutable.
struct InkPreview {
    QImage image;
    quint64 generation=0, revision=0;
    int block=1;
};
class CompositionReader {
public:
    ~CompositionReader();
    InkPreview takeInk(){return std::exchange(m_ink,InkPreview{});}
private:
    InkPreview m_ink;
    bool m_reduced=false;
public:
    void reset(PaintCore *core,PaintSession *session,bool keepSources=false);
    bool hasUnreadTiles() const { return m_packet && !m_packet->nodes.isEmpty(); }
    bool retryRequested() const { return m_retryRequested; }
    CompositionPacketPtr poll(PaintCore *core,PaintSession *session,const PaintSessionInfo &state,
                              const CompositionViewRequest &view,QString &fallback);
private:
    quint32 m_maxNodes=0;
    PaintCore *m_core=nullptr;
    PaintSession *m_session=nullptr;
    bool m_retryRequested=false;
    quint64 m_lease=0,m_next=0,m_attemptRevision=~quint64(0),m_serial=0,m_epoch=0,m_generation=0;
    std::shared_ptr<CompositionPacket> m_packet;
    QHash<quint64,std::weak_ptr<const CompositionTileData>> m_cache;
    QVector<CompositionPacketPtr> m_recent; // optional two-state immutable transport reuse
};
