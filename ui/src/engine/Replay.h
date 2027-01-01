#pragma once
#include <QObject>
#include "CompositionPacket.h"
#include <deque>
#include <QTemporaryDir>
#include <QImage>
#include <QUrl>
#include <QTimer>
#include <QPointer>
#include <QQuickItem>

class PaintCoreClient;
class Replay final : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool compatibility READ compatibility WRITE setCompatibility NOTIFY changed)
    Q_PROPERTY(bool gpuAvailable READ gpuAvailable NOTIFY availabilityChanged)
    Q_PROPERTY(bool gpuMode READ gpuMode WRITE setGpuMode NOTIFY changed)
    Q_PROPERTY(bool recording READ recording WRITE setRecording NOTIFY changed)
    Q_PROPERTY(int resolution READ resolution WRITE setResolution NOTIFY changed)
    Q_PROPERTY(int count READ count NOTIFY changed)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
    Q_PROPERTY(int progress READ progress NOTIFY changed)
    Q_PROPERTY(QString error READ error NOTIFY changed)
    Q_PROPERTY(QUrl directory READ directory NOTIFY changed)
public:
    explicit Replay(PaintCoreClient *client);
    bool recording() const { return enabled; }
    int resolution() const { return height; }
    int count() const { return int(files.size()+history.size()); }
    int cached() const { return int(files.size()); }
    Q_PROPERTY(int cached READ cached NOTIFY changed)
    QByteArray prepareFile(bool opening);
    void finishOpen(bool success);
    bool flushHistory();
    bool cleared=false;
    bool compatibility() const { return compatible; }
    void setCompatibility(bool value);
    bool gpuAvailable() const {return available;}
    bool gpuMode() const { return direct; }
    void setGpuMode(bool value);
    CompositionPacketPtr packetAt(int i) const;
    void capture(const CompositionPacketPtr &packet);
    bool busy() const { return exporting || loading || saving; }
    int progress() const { return percent; }
    QString error() const { return failure; }
    QUrl directory() const { return QUrl::fromLocalFile(folder); }
    void setRecording(bool value);
    Q_INVOKABLE void setDefaultRecording(bool value);
    void setResolution(int value);
    void bind(QQuickItem *item) { view=item; }
    Q_INVOKABLE QUrl frameAt(int index) const;
    Q_INVOKABLE void exportVideo(QUrl url,int fps,int seconds,int hold);
    Q_INVOKABLE void clear();
signals:
    void changed();
    void availabilityChanged();
private:
    void refresh();
    void sample();
    void store(QImage image,QImage patch={},QRectF area={});
    void resetFiles();
    std::shared_ptr<QTemporaryDir> staging,opening;
    bool clearing=false;
    void dropFrame(size_t index);
    void resetHistory();
    struct Entry { CompositionPacketPtr packet; quint64 bytes,sequence; };
    std::deque<Entry> history;
    QHash<const CompositionTileData*,int> references;
    quint64 retained=0;
    bool compatible=false, budgetFallback=false;
    bool direct=false,available=false;
    quint64 frameSerial=0;
    PaintCoreClient *source;
    QPointer<QQuickItem> view;
    QTimer timer;
    bool enabled=false, saving=false, loading=false, exporting=false, grabbing=false;
    int height=1080,percent=-1;
    quint64 generation=0, revision=~quint64(0), serial=0;
    QString folder, failure;
    QStringList files;
    QByteArray lastDigest;
};
