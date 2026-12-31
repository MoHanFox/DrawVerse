#include "ReplayItem.h"
#include "CompositionNode.h"
#include <QQuickWindow>
#include <cmath>

namespace {
// Charge a unique tile once even when shared by many consecutive frames.
quint64 cost(const CompositionTileData &t) {
    return sizeof(t)+quint64(t.bytes.size())+quint64(t.dabs.size())*sizeof(DisplayDab)
        +(t.plane?16384:0)+(t.coatBase?65536:0);
}
}
void Replay::dropFront() {
    const auto &item=history.front();
    retained-=item.bytes;
    for(const auto &t:item.packet->data)if(t) {
        auto it=references.find(t.get());
        if(--it.value()==0){retained-=cost(*t);references.erase(it);}
    }
    history.pop_front();
}
void Replay::resetHistory() {
    references.clear();
    history.clear();
    retained=0;
}
CompositionPacketPtr Replay::packetAt(int i) const {
    return direct && i>=0 && i<count()?history[size_t(i)].packet:nullptr;
}
void Replay::capture(const CompositionPacketPtr &p) {
    if(!direct || !enabled || !p || p->preview || p->transform || p->adjustment ||
       p->info.key.document_generation!=generation || p->info.key.revision==revision)return;
    const quint64 budget=std::min<quint64>(256ull<<20,CompositionBudget::transportLimit()/3);
    const quint64 metadata=sizeof(CompositionPacket)+p->tiles.size()*sizeof(PaintCompositionTile)
        +p->data.size()*sizeof(void*)*2+p->nodes.size()*sizeof(PaintCompositionNode)
        +p->ranges.size()*sizeof(std::array<quint32,9>)+p->operations.size()*sizeof(PaintCompositionOperation);
    for(const auto &t:p->data)if(t && ++references[t.get()]==1)retained+=cost(*t);
    retained+=metadata;
    history.push_back({p,metadata});
    revision=p->info.key.revision;
    while(!history.empty() && (retained>budget || history.size()>600))dropFront();
    if(history.empty())failure=tr("Replay frame exceeds memory budget");
    else failure.clear();
    emit changed();
}
void Replay::setGpuMode(bool value) {
    if(value==direct || exporting)return;
    direct=value;
    revision=~quint64(0);
    failure.clear();
    percent=-1;
    refresh();
    emit changed();
}

ReplayItem::ReplayItem(QQuickItem *parent):QQuickItem(parent) {
    setFlag(ItemHasContents);
}
void ReplayItem::setRecorder(QObject *object) {
    if(replay==object)return;
    if(replay)disconnect(replay,nullptr,this,nullptr);
    replay=qobject_cast<Replay*>(object);
    if(replay)connect(replay,&Replay::changed,this,&QQuickItem::update);
    emit recorderChanged();
    update();
}
void ReplayItem::setIndex(int value) {
    if(value==position)return;
    position=value;
    emit indexChanged();
    update();
}
QSGNode *ReplayItem::updatePaintNode(QSGNode *old,UpdatePaintNodeData *) {
    auto *node=static_cast<CompositionNode*>(old);
    const auto frame=replay?replay->packetAt(position):nullptr;
    if(!frame || !window() || width()<1 || height()<1){delete node;return nullptr;}
    const QSize doc(int(frame->info.document_width),int(frame->info.document_height));
    if(doc.isEmpty()){delete node;return nullptr;}
    const auto fit=QSizeF(doc).scaled(size(),Qt::KeepAspectRatio);
    auto full=std::make_shared<CompositionPacket>(*frame);
    full->info.key.request_id=++request; // Playback may seek backwards.
    full->pixels=(fit*window()->effectiveDevicePixelRatio()).toSize().expandedTo({1,1});
    full->region=QRectF(QPointF(),QSizeF(doc));
    full->lod=std::clamp(int(std::floor(std::log2(double(doc.width())/full->pixels.width()))),0,6);
    if(node && !node->sync(full)){delete node;node=nullptr;}
    if(!node) {
        QPointer<ReplayItem> owner(this);
        node=CompositionNode::create(window(),full,counters,[owner](QString reason,CompositionPacketPtr) {
            if(owner && !reason.isEmpty())QMetaObject::invokeMethod(owner,[owner,reason]{
                if(owner)emit owner->unavailable(reason);
            },Qt::QueuedConnection);
        },[](CompositionPacketPtr){});
    }
    if(node)node->setRect(QRectF((width()-fit.width())/2,(height()-fit.height())/2,fit.width(),fit.height()));
    return node;
}
