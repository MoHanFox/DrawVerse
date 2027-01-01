#include "Replay.h"
#include "PaintCoreClient.h"
#include <QtConcurrentRun>
#include <QFutureWatcher>
#include <QDir>
#include <QPainter>
#include <QQuickItemGrabResult>
#include <QSettings>
#include <QSaveFile>
#include <QStandardPaths>
#include <QStorageInfo>
#include <QRegularExpression>
#include <QUuid>
#include <QDateTime>
#include <QBuffer>
#include <QCryptographicHash>

namespace {
// Serialize writes and save-as copies, including the last frame of a closing file.
QThreadPool &disk() {
    static QThreadPool pool;
    static const bool init=[] {pool.setMaxThreadCount(1);return true;}();
    Q_UNUSED(init)
    return pool;
}
template<class Work,class Done>
void submit(QObject *owner,Work work,Done done) {
    using Result=decltype(work());
    auto *watch=new QFutureWatcher<Result>(owner);
    QObject::connect(watch,&QFutureWatcher<Result>::finished,owner,[watch,done] {
        watch->deleteLater();
        done(watch->result());
    });
    watch->setFuture(QtConcurrent::run(&disk(),work));
}
QStringList frames(const QString &dir) {
    if(dir.isEmpty())return {};
    static const QRegularExpression own("^dv-[0-9]{13}-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\\.jpg$");
    return QDir(dir).entryList({"dv-*.jpg"},QDir::Files|QDir::NoSymLinks,QDir::Name).filter(own);
}
QSize target(PaintCoreClient *c,int height) {
    QSize size(c->documentWidth(),c->documentHeight());
    if(size.isEmpty())return {};
    return size.boundedTo(size.scaled(height*16/9,height,Qt::KeepAspectRatio)).expandedTo({2,2});
}
}

Replay::Replay(PaintCoreClient *client):QObject(client),source(client) {
    const auto config=client->settingsFile();
    auto prefs=config.isEmpty()?QSettings(QSettings::IniFormat,QSettings::UserScope,"DrawVerse","DrawVerse")
                                :QSettings(config,QSettings::IniFormat);
    setProperty("settingsPath",prefs.fileName());
    compatible=prefs.value("replay/compatibility",false).toBool();
    enabled=prefs.value("replay/enabled",false).toBool();
    height=qBound(360,prefs.value("replay/height",1080).toInt(),2160);
    timer.setInterval(125);
    timer.setSingleShot(true);
    connect(&timer,&QTimer::timeout,this,&Replay::sample);
    connect(client,&PaintCoreClient::stateChanged,this,&Replay::refresh);
    auto capabilities=[this] {
        const bool next=source->gpuCompositionEnabled() && bool(source->compositionPacket());
        if(next!=available){available=next;emit availabilityChanged();}
        if(direct && !source->gpuCompositionEnabled())setGpuMode(false);
        else if(enabled && !compatible && !direct && next && !busy())setGpuMode(true);
    };
    connect(client,&PaintCoreClient::frameChanged,this,capabilities);
    connect(client,&PaintCoreClient::computeChanged,this,capabilities);
    connect(client,&PaintCoreClient::frameChanged,this,[this] {
        if(!enabled || direct)return;
        if(!source->drawing() && revision!=source->revision())sample();
        else if(source->drawing() && !timer.isActive())timer.start();
    });
}
void Replay::setCompatibility(bool value) {
    if(compatible==value)return;
    compatible=value;
    budgetFallback=false;
    QSettings(property("settingsPath").toString(),QSettings::IniFormat).setValue("replay/compatibility",value);
    setGpuMode(!compatible && available);
    emit changed();
}
void Replay::setRecording(bool value) {
    enabled=value;
    failure.clear();
    if(enabled && !compatible && available && !busy())setGpuMode(true);
    refresh();
    emit changed();
}
void Replay::setDefaultRecording(bool value) {
    QSettings(property("settingsPath").toString(),QSettings::IniFormat).setValue("replay/enabled",value);
    setRecording(value);
}
void Replay::setResolution(int value) {
    height=qBound(360,value,2160);
    QSettings(property("settingsPath").toString(),QSettings::IniFormat).setValue("replay/height",height);
    refresh();
    emit changed();
}
void Replay::refresh() {
    if(source->closing()){timer.stop();resetHistory();return;}
    if(!source->ready() || source->fileBusy())return;
    if(generation!=source->generation()){
        budgetFallback=false;
        generation=source->generation();
        if(!opening)resetFiles();
    }
    if(enabled && !staging && generation)resetFiles();
    source->setSyncOutputSize(this,enabled && !direct?target(source,height):QSize());
    if(direct) {
        timer.stop();
        if(enabled && history.empty() && revision!=source->revision())capture(source->compositionPacket());
        return;
    }
    if(enabled && !timer.isActive() && (source->drawing() || revision!=source->revision()))timer.start();
    if(!enabled)timer.stop();
}
void Replay::resetFiles() {
    ++serial;
    resetHistory();
    staging=opening ? std::move(opening) : std::make_shared<QTemporaryDir>();
    folder=staging->isValid()?staging->path():QString();
    files=frames(folder);
    revision=files.isEmpty()?~quint64(0):source->revision();
    failure.clear();
    lastDigest.clear();
    cleared=loading=saving=clearing=false;
    percent=-1;
    emit changed();
}
QByteArray Replay::prepareFile(bool open) {
    if(open){
        opening=std::make_shared<QTemporaryDir>();
        return opening->isValid()?opening->path().toUtf8():QByteArray{};
    }
    if(!staging)resetFiles();
    if(saving || clearing)disk().waitForDone();
    if(!flushHistory())return {};
    return folder.toUtf8();
}
void Replay::finishOpen(bool success) {
    if(success && opening) {
        budgetFallback=false;
        generation=source->generation();
        resetFiles();
    }
    opening.reset();
}
QUrl Replay::frameAt(int index) const {
    if(index<0 || index>=files.size())return {};
    return QUrl::fromLocalFile(folder+"/"+files.at(index));
}
void Replay::sample() {
    if(direct)return;
    if(enabled && source->drawing() && !source->closing())timer.start();
    if(!enabled || loading || saving || grabbing || folder.isEmpty() ||
       source->closing() || !source->ready() || source->fileBusy() ||
       source->generation()!=generation || source->frame(1).isNull())return;
    if(!source->drawing()) {
        if(!source->committedOverviewReady() || revision==source->revision())return;
        revision=source->revision();
        store(source->frame(1));
        return;
    }
    if(!view || !view->isVisible() || !view->window() || source->selectionTool() ||
       source->eyedropperTool() || source->moveTool() || source->bucketTool() ||
       source->liquifyActive() || source->transformActive() || source->adjustmentActive())return;
    const QRectF doc=view->property("documentRect").toRectF();
    const QRectF area=view->property("visibleDocumentRect").toRectF();
    const QSizeF extent(view->width(),view->height());
    if(doc.isEmpty() || area.isEmpty() || extent.isEmpty())return;
    auto grab=view->grabToImage(extent.toSize().scaled(1280,720,Qt::KeepAspectRatio));
    if(!grab)return;
    grabbing=true;
    const auto ticket=serial;
    connect(grab.data(),&QQuickItemGrabResult::ready,this,[this,grab,ticket,doc,extent,area] {
        grabbing=false;
        if(ticket!=serial || !enabled || direct || saving)return;
        if(!source->drawing()){sample();return;}
        const QImage image=grab->image();
        const auto crop=QTransform::fromScale(image.width()/extent.width(),image.height()/extent.height())
            .mapRect(doc).toAlignedRect().intersected(image.rect());
        if(crop.isEmpty())return;
        revision=~quint64(0);
        store(source->frame(1),image.copy(crop),area);
    },Qt::SingleShotConnection);
}
void Replay::store(QImage image,QImage patch,QRectF area) {
    const auto ticket=serial;
    const auto path=folder;
    const auto size=target(source,height);
    const QSize canvas(source->documentWidth(),source->documentHeight());
    if(size.isEmpty() || canvas.isEmpty())return;
    const auto name="dv-"+QString::number(QDateTime::currentMSecsSinceEpoch())+"-"+
        QUuid::createUuid().toString(QUuid::WithoutBraces)+".jpg";
    saving=true;
    const auto previous=lastDigest;
    const auto keep=staging;
    submit(this,[=]() -> QByteArray {
        Q_UNUSED(keep)
        if(!QDir().mkpath(path))return {};
        QStorageInfo storage(path);
        if(storage.isValid() && storage.bytesAvailable()<256*1024*1024)return {};
        QImage output(size,QImage::Format_RGB32);
        if(output.isNull())return {};
        output.fill(Qt::white);
        QPainter p(&output);
        p.setRenderHint(QPainter::SmoothPixmapTransform);
        p.drawImage(output.rect(),image);
        if(!patch.isNull()) {
            const auto dst=QTransform::fromScale(double(size.width())/canvas.width(),
                double(size.height())/canvas.height()).mapRect(area);
            p.fillRect(dst,Qt::white);
            p.drawImage(dst,patch);
        }
        p.end();
        QBuffer encoded;
        if(!encoded.open(QIODevice::WriteOnly) || !output.save(&encoded,"JPEG",92))return {};
        const auto digest=QCryptographicHash::hash(encoded.data(),QCryptographicHash::Sha256);
        if(digest==previous)return digest;
        QSaveFile file(path+"/"+name);
        if(!file.open(QIODevice::WriteOnly) || file.write(encoded.data())!=encoded.size() || !file.commit())return {};
        return digest;
    },[this,ticket,name](const QByteArray &digest) {
        if(ticket!=serial)return;
        saving=false;
        if(!digest.isEmpty()) {
            if(digest!=lastDigest)files.append(name);
            lastDigest=digest;
            if(enabled && revision!=source->revision() && !timer.isActive())timer.start();
        }
        else {enabled=false;revision=~quint64(0);failure=tr("Replay storage unavailable");refresh();}
        emit changed();
    });
}
void Replay::clear() {

    if(busy() || folder.isEmpty())return;
    const auto path=folder;
    enabled=false;
    timer.stop();
    source->setSyncOutputSize(this,{});
    resetHistory();
    revision=~quint64(0);
    cleared=true;
    clearing=true;
    emit source->stateChanged();
    const auto names=files;
    loading=true;
    const auto ticket=serial;
    emit changed();
    submit(this,[path,names] {
        for(const auto &name:names)QFile::remove(path+"/"+name);
        return frames(path);
    },[this,ticket](const QStringList &left) {
        if(ticket!=serial)return;
        clearing=false;
        files=left;
        lastDigest.clear();
        percent=-1;
        loading=false;
        failure=left.isEmpty()?QString():tr("Could not clear all frames");
        emit changed();
    });
}
