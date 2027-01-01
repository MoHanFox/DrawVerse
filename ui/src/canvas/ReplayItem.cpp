#include "ReplayItem.h"
#include "CompositionNode.h"
#include <QQuickWindow>
#include <cmath>
#include <QSaveFile>
#include <QSet>
#include <QDateTime>
#include <QUuid>
#include "engine/PaintCoreClient.h"

namespace {
// Charge a unique tile once even when shared by many consecutive frames.
quint64 cost(const CompositionTileData &t) {
    return sizeof(t)+quint64(t.bytes.size())+quint64(t.dabs.size())*sizeof(DisplayDab)
        +(t.plane?16384:0)+(t.coatBase?65536:0);
}
}
void Replay::dropFrame(size_t index) {
    const auto &item=history[index];
    retained-=item.bytes;
    for(const auto &t:item.packet->data)if(t) {
        auto it=references.find(t.get());
        if(--it.value()==0){retained-=cost(*t);references.erase(it);}
    }
    history.erase(history.begin()+index);
}
void Replay::resetHistory() {
    references.clear();
    history.clear();
    retained=0;
}
CompositionPacketPtr Replay::packetAt(int i) const {
    return i>=cached() && i<count()?history[size_t(i-cached())].packet:nullptr;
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
    history.push_back({p,metadata,++frameSerial});
    // Check the incoming frame alone before evicting any recorded frames.
    // Shared tiles count once, even when several layers refer to them.
    if(retained>budget){
        quint64 standalone=metadata;
        QSet<const CompositionTileData*> seen;
        for(const auto &t:p->data){
            if(!t || seen.contains(t.get()))continue;
            seen.insert(t.get());
            standalone+=cost(*t);
            if(standalone>budget)break;
        }
        if(standalone>budget){
            dropFrame(history.size()-1);
            // Persist prior GPU frames first. Keep the preference unchanged and
            // suppress automatic GPU retries for this document only.
            budgetFallback=true;
            setGpuMode(false);
            if(direct)budgetFallback=false;
            return;
        }
    }
    revision=p->info.key.revision;
    // Thin the densest interval, preserving the start and latest result.
    while(history.size()>1 && (retained>budget || history.size()>600)){
        size_t victim=0;
        quint64 shortest=~quint64(0);
        for(size_t i=1;i+1<history.size();++i){
            const auto span=history[i+1].sequence-history[i-1].sequence;
            if(span<shortest){shortest=span;victim=i;}
        }
        dropFrame(victim);
    }
    failure.clear();
    emit changed();
}
void Replay::setGpuMode(bool value) {
    if(value==direct || exporting || (value && (budgetFallback || !source->compositionPacket())))return;
    if(!value && !flushHistory())return;
    direct=value;
    revision=~quint64(0);
    failure.clear();
    percent=-1;
    refresh();
    emit changed();
}

bool Replay::flushHistory() {
    if(history.empty())return true;
    if(folder.isEmpty())return false;
    QQuickWindow window;
    window.setColor(Qt::white);
    auto *item=new ReplayItem(window.contentItem());
    item->setRecorder(this);
    bool failed=false;
    connect(item,&ReplayItem::unavailable,&window,[&](QString){failed=true;});
    while(!history.empty()){
        const auto &p=history.front().packet;
        const QSize native(p->info.document_width,p->info.document_height);
        const auto size=native.boundedTo(native.scaled(height*16/9,height,Qt::KeepAspectRatio)).expandedTo({2,2});
        window.resize(size);
        item->setSize(size);
        item->setIndex(cached());
        item->update();
        auto image=window.grabWindow();
        if(image.isNull() || failed){failure=tr("Cannot render replay");emit changed();return false;}
        const auto name="dv-"+QString::number(QDateTime::currentMSecsSinceEpoch())+"-"+
            QUuid::createUuid().toString(QUuid::WithoutBraces)+".jpg";
        QSaveFile file(folder+"/"+name);
        if(!file.open(QIODevice::WriteOnly) || !image.save(&file,"JPEG",92) || !file.commit()){
            failure=tr("Cannot store replay");emit changed();return false;
        }
        files.append(name);
        dropFrame(0);
    }
    emit changed();
    return true;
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
