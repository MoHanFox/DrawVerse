#pragma once
#include <QQuickItem>
#include <QPointer>
#include "engine/Replay.h"

class ReplayItem : public QQuickItem {
    Q_OBJECT
    Q_PROPERTY(QObject* recorder READ recorder WRITE setRecorder NOTIFY recorderChanged)
    Q_PROPERTY(int index READ index WRITE setIndex NOTIFY indexChanged)
public:
    explicit ReplayItem(QQuickItem *parent=nullptr);
    QObject *recorder() const { return replay.data(); }
    void setRecorder(QObject *object);
    int index() const { return position; }
    void setIndex(int value);
signals:
    void recorderChanged();
    void indexChanged();
    void unavailable(QString reason);
protected:
    QSGNode *updatePaintNode(QSGNode *,UpdatePaintNodeData *) override;
private:
    QPointer<Replay> replay;
    int position=0;
    quint64 request=0;
    std::shared_ptr<CompositionCounters> counters=std::make_shared<CompositionCounters>();
};
