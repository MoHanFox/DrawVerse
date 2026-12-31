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
    enabled=prefs.value("replay/enabled",false).toBool();
    height=qBound(360,prefs.value("replay/height",1080).toInt(),2160);
    timer.setInterval(125);
    timer.setSingleShot(true);
    connect(&timer,&QTimer::timeout,this,&Replay::sample);
    connect(client,&PaintCoreClient::stateChanged,this,&Replay::refresh);
    connect(client,&PaintCoreClient::frameChanged,this,[this] {
        if(!enabled || direct)return;
        if(!source->drawing() && revision!=source->revision())sample();
        else if(source->drawing() && !timer.isActive())timer.start();
    });
}
void Replay::setRecording(bool value) {
    enabled=value;
    failure.clear();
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
    const bool fresh=generation!=source->generation();
    if(fresh)resetHistory();
    generation=source->generation();
    const QString project=source->documentUrl().toLocalFile();
    QString path=project.isEmpty()?QString():project+".replay";
    if(path.isEmpty() && !fresh)path=folder;
    if(path.isEmpty() && enabled && generation)
        path=QStandardPaths::writableLocation(QStandardPaths::AppLocalDataLocation)
            +"/Replay/"+QUuid::createUuid().toString(QUuid::WithoutBraces);
    if(fresh || folder!=path)load(path,!fresh);
    source->setSyncOutputSize(this,enabled && !direct?target(source,height):QSize());
    if(direct) {
        timer.stop();
        if(enabled && history.empty() && revision!=source->revision())capture(source->compositionPacket());
        return;
    }
    if(enabled && !timer.isActive() && (source->drawing() || revision!=source->revision()))timer.start();
    if(!enabled)timer.stop();
}
void Replay::load(QString path,bool migrate) {
    const auto ticket=++serial;
    const auto old=migrate?folder:QString();
    folder=path;
    files.clear();
    lastDigest.clear();
    failure.clear();
    revision=~quint64(0);
    loading=!path.isEmpty();
    saving=false;
    emit changed();
    if(!loading)return;
    const auto initialRevision=source->revision();
    const bool unsaved=old.startsWith(QStandardPaths::writableLocation(QStandardPaths::AppLocalDataLocation)+"/Replay/");
    submit(this,[path,old,unsaved] {
        if(!old.isEmpty() && old!=path) {
            const auto names=frames(old);
            if(unsaved && !QFile::exists(path) && QDir().rename(old,path))
                return qMakePair(names,true);
            if(!names.isEmpty() && !QDir().mkpath(path))return qMakePair(QStringList{},false);
            for(const auto &name:names) {
                const auto dest=path+"/"+name;
                if(!QFile::exists(dest) && !QFile::copy(old+"/"+name,dest))
                    return qMakePair(frames(path),false);
            }
            if(unsaved) {
                for(const auto &name:names)QFile::remove(old+"/"+name);
                QDir().rmdir(old);
            }
        }
        return qMakePair(frames(path),true);
    },[this,ticket,initialRevision](const auto &result) {
        if(ticket!=serial)return;
        files=result.first;
        loading=false;
        if(!result.second)failure=tr("Replay copy failed");
        if(!files.isEmpty() && !source->modified())revision=initialRevision;
        if(enabled)timer.start();
        emit changed();
    });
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
    submit(this,[=]() -> QByteArray {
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
    if(direct){resetHistory();emit changed();return;}
    if(busy() || folder.isEmpty())return;
    const auto path=folder;
    const auto names=files;
    loading=true;
    const auto ticket=serial;
    emit changed();
    submit(this,[path,names] {
        for(const auto &name:names)QFile::remove(path+"/"+name);
        return frames(path);
    },[this,ticket](const QStringList &left) {
        if(ticket!=serial)return;
        files=left;
        lastDigest.clear();
        percent=-1;
        loading=false;
        failure=left.isEmpty()?QString():tr("Could not clear all frames");
        emit changed();
    });
}
