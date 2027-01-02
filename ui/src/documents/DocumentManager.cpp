#include "engine/Replay.h"
#include "documents/DocumentManager.h"
#include "platform/InteractionTrace.h"
#include <QQmlEngine>
#include <QQuickItemGrabResult>
#include <QPainter>
#include <QChronoTimer>
#include <QQuickWindow>
#include <QGuiApplication>
#include <QCursor>
#include <QClipboard>
#include <QMimeData>
#include <QTemporaryDir>
#include <QSettings>
#include <QImage>
#include <QQuickImageProvider>
#include <QImageReader>
#include <QBuffer>
#include <QFileInfo>
#include <QFile>
#include <QDataStream>
#include <QtEndian>
#include <cmath>
#include <bit>
#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QProcess>
#include <QtCore/private/qzipreader_p.h>

namespace {
// Load only a thumbnail or sampled rows of the merged image on the provider thread.
static QImage psdPreview(const QString &path, QSize bounds) {
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly) || file.read(6) != QByteArray("8BPS\0\1",6)
        || !file.seek(12)) return {};
    QDataStream in(&file);
    quint16 channels, bits, mode;
    quint32 h, w, length;
    in >> channels >> h >> w >> bits >> mode >> length;
    if (!w || !h || w > 30000 || h > 30000 || channels < 1 || channels > 56
        || !file.seek(file.pos()+length)) return {};
    in >> length;
    const auto end = file.pos()+length;
    if (end > file.size()) return {};
    // Prefer the merged image over Photoshop's small embedded JPEG.
    const auto resources=file.pos();
    const auto merged=[&]() -> QImage {
        if (!file.seek(end) || (mode != 3 && mode != 1) || (bits != 8 && bits != 16 && bits != 32)
            || (mode == 3 && channels < 3)) return {};
        in >> length;
        if (!file.seek(file.pos()+length)) return {};
        quint16 compression;
        in >> compression;
        if (compression > 1 || in.status() != QDataStream::Ok) return {};
        const int stride = int(w)*(bits/8);
        QByteArray sizes;
        if (compression) {
            const int count = int(h)*channels*2;
            sizes = file.read(count);
            if (sizes.size() != count) return {};
        }
        const QSize source{int(w),int(h)};
        const auto target=source.scaled(bounds.boundedTo(source),Qt::KeepAspectRatio).expandedTo(QSize(1,1));
        QImage result(source.scaled((target*2).boundedTo(source),Qt::KeepAspectRatio).expandedTo(QSize(1,1)),QImage::Format_RGB888);
        if (result.isNull()) return {};
        qint64 offset = file.pos();
        for (int c=0; c<(mode==1 ? 1 : 3); ++c) {
            int dst=0;
            for (int y=0; y<int(h); ++y) {
                const int n = compression ? qFromBigEndian<quint16>(sizes.constData()+2*(c*h+y)) : stride;
                offset += n;
                if (dst>=result.height() || y!=(2*dst+1)*int(h)/(2*result.height())) continue;
                if (!file.seek(offset-n)) return {};
                auto row=file.read(n);
                if (row.size()!=n) return {};
                if (compression) {
                    QByteArray decoded;
                    decoded.reserve(stride);
                    for (int i=0; i<n && decoded.size()<stride;) {
                        const int k=qint8(row.at(i++));
                        if (k==-128) continue;
                        if (k<0 && i<n) decoded.append(1-k,row.at(i++));
                        else if (k>=0 && i+k<n) { decoded.append(row.constData()+i,k+1); i+=k+1; }
                        else return {};
                    }
                    if (decoded.size()!=stride) return {};
                    row=decoded;
                }
                auto *line=result.scanLine(dst++);
                for (int x=0;x<result.width();++x) {
                    const auto *p=row.constData()+((2*x+1)*int(w)/(2*result.width()))*(bits/8);
                    int value=quint8(*p);
                    if (bits==32) {
                        const float f=std::bit_cast<float>(qFromBigEndian<quint32>(p));
                        const float v=std::isfinite(f) ? qBound(0.f,f,1.f) : 0.f;
                        value=qRound(255.f*(v<=0.0031308f ? 12.92f*v : 1.055f*std::pow(v,1.f/2.4f)-0.055f));
                    }
                    line[3*x+c]=uchar(value);
                    if (mode==1) line[3*x+1]=line[3*x+2]=uchar(value);
                }
            }
        }
        return result.scaled(target,Qt::IgnoreAspectRatio,Qt::SmoothTransformation);
    };
    if (auto image=merged(); !image.isNull()) return image;
    in.resetStatus();
    if (!file.seek(resources)) return {};
    while (file.pos()+12 <= end && file.read(4) == "8BIM") {
        quint16 id;
        quint8 name;
        in >> id >> name;
        if (!file.seek(file.pos()+(name|1))) return {};
        in >> length;
        const auto next = file.pos()+length+(length&1);
        if (next > end) return {};
        if ((id == 1036 || id == 1033) && length > 28 && length <= 8*1024*1024) {
            quint32 format;
            in >> format;
            if (format == 1 && file.seek(file.pos()+24)) {
                QBuffer buffer;
                buffer.setData(file.read(length-28));
                buffer.open(QIODevice::ReadOnly);
                QImageReader reader(&buffer,"jpeg");
                if (reader.size().isValid()) {
                    reader.setScaledSize(reader.size().scaled(bounds.boundedTo(reader.size()), Qt::KeepAspectRatio).expandedTo(QSize(1,1)));
                    auto image = reader.read();
                    if (!image.isNull()) return id == 1033 ? image.rgbSwapped() : image;
                }
            }
        }
        if (!file.seek(next)) return {};
    }
    return {};
}
class RecentPreview final : public QQuickImageProvider {
public:
    RecentPreview() : QQuickImageProvider(Image, ForceAsynchronousImageLoading) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override {
        const auto path = QString::fromUtf8(QByteArray::fromBase64(
            id.section('/', 0, 0).toLatin1(), QByteArray::Base64UrlEncoding));
        if (path.endsWith(".psd", Qt::CaseInsensitive)) {
            auto image = psdPreview(path, requested.isEmpty() ? QSize(640,480) : requested.boundedTo(QSize(1024,768)));
            if (size) *size = image.size();
            return image;
        }
        QBuffer thumbnail;
        QImageReader reader;
        if (path.endsWith(".ora", Qt::CaseInsensitive) || path.endsWith(".dvs", Qt::CaseInsensitive)) {
            QZipReader archive(path);
            const QString name = QStringLiteral("Thumbnails/thumbnail.png");
            for (const auto &entry : archive.fileInfoList()) {
                if (entry.filePath != name) continue;
                if (!entry.isFile || entry.size <= 0 || entry.size > 8 * 1024 * 1024) return {};
                thumbnail.setData(archive.fileData(name));
                break;
            }
            if (!thumbnail.open(QIODevice::ReadOnly)) return {};
            reader.setDevice(&thumbnail);
        } else {
            reader.setFileName(path);
        }
        reader.setAutoTransform(true);
        const QSize original = reader.size();
        const QSize bounds = requested.isEmpty() ? QSize(440,330) : requested;
        if (original.width() > bounds.width() || original.height() > bounds.height())
            reader.setScaledSize(original.scaled(bounds, Qt::KeepAspectRatio).expandedTo(QSize(1,1)));
        QImage image = reader.read();
        if (size) *size = image.size();
        return image;
    }
};
}
static std::unique_ptr<QSettings> canvasSettings(const PaintCoreClient *client);
#include <QTimer>
#include <QUuid>
#include <QScreen>
#include <algorithm>

namespace {QString uid(){return QUuid::createUuid().toString(QUuid::WithoutBraces);}}
DocumentManager::DocumentManager(QObject *parent):QObject(parent),m_drag(this) {
    m_groups.insert("main",{});
    connect(&m_drag,&WindowDrag::moved,this,[this](QPoint global,bool suppressed) {
        QString target;
        if(!suppressed)for(auto it=m_targets.cbegin();it!=m_targets.cend();++it) {
            auto *item=it.value().data();if(!item || !item->isVisible() || !item->window() || !item->window()->isVisible() || it.key()==m_dragHost)continue;
            const QRectF area(item->mapToGlobal({0,0}),QSizeF(item->width(),std::min(qreal(28),item->height())));
            if(area.contains(global)){target=it.key();break;}
        }
        if(target!=m_dragTarget){m_dragTarget=target;emit dragChanged();}
    });
    connect(&m_drag,&WindowDrag::finished,this,[this](bool cancelled) {
        const auto host=m_dragHost,target=m_dragTarget;m_dragHost.clear();m_dragTarget.clear();emit dragChanged();
        if(cancelled){m_groups=m_dragGroups;m_documents=m_dragDocuments;emit groupsChanged();emit documentsChanged();return;}
        if(!target.isEmpty()) {
            const auto ids=m_groups.value(host).documents;
            for(const auto &id:ids)moveDocument(id,target);
        }
    });
}
void DocumentManager::track(PaintCoreClient *client) {
    // Invokable getters expose these objects to JS; ownership remains with the
    // application/manager, including the externally supplied first client.
    QQmlEngine::setObjectOwnership(client,QQmlEngine::CppOwnership);
    if(m_initial && client!=m_initial)client->restoreLongTaskDelay(m_initial->longTaskDelay());
    m_clients.append(client);
    client->enableRecovery();
    connect(client, &PaintCoreClient::recentFileVisited, this,
            [this](const QUrl &url) { updateRecent(url, true); });
    connect(client,&PaintCoreClient::longTaskDelayChanged,this,[this,client]{if(m_syncProgressDelay || m_quitting)return;m_syncProgressDelay=true;for(const auto &other:m_clients)if(other && other!=client && !m_stopped.contains(other))other->restoreLongTaskDelay(client->longTaskDelay());m_syncProgressDelay=false;});
    if(!m_brushPreferenceWriter)m_brushPreferenceWriter=client;
    client->setBrushPreferencePersistenceEnabled(client==m_brushPreferenceWriter);
    // One application brush preference state. Restore publishes a copy without
    // requesting another disk save, so inactive documents cannot overwrite it.
    connect(client->brushLibrary(),&BrushLibrary::persistRequested,this,[this,client](const QByteArray &state){
        InteractionTrace::Scope trace("preferences.broadcast");
        if(m_quitting)return;
        m_brushPreferenceState=state;
        for(const auto &other:m_clients)if(other && other!=client && !m_stopped.contains(other))other->restoreBrushPreferences(state,client->brushLibrary());
        if(m_brushPreferenceWriter && client!=m_brushPreferenceWriter)m_brushPreferenceWriter->persistBrushPreferences(state);
    });
    connect(client,&PaintCoreClient::stateChanged,this,[this,client,initialized=false]() mutable {
        if(initialized || !client->ready())return;initialized=true;
        if(!m_brushPreferenceState.isEmpty())client->restoreBrushPreferences(m_brushPreferenceState);
        else if(m_brushPreferenceWriter && client!=m_brushPreferenceWriter && m_brushPreferenceWriter->ready())client->restoreBrushPreferences(m_brushPreferenceWriter->brushLibrary()->snapshot());
    });
    connect(client,&PaintCoreClient::stateChanged,this,&DocumentManager::documentsChanged);
    connect(client,&PaintCoreClient::stopped,this,[this,client] {
        m_stopped.insert(client);
        if(client==m_brushPreferenceWriter && !m_quitting){
            client->setBrushPreferencePersistenceEnabled(false);m_brushPreferenceWriter=nullptr;
            for(const auto &other:m_clients)if(other && !m_stopped.contains(other)){m_brushPreferenceWriter=other;other->setBrushPreferencePersistenceEnabled(true);other->persistBrushPreferences(m_brushPreferenceState.isEmpty()?other->brushLibrary()->snapshot():m_brushPreferenceState);break;}
        }
        if(m_quitting && std::all_of(m_clients.cbegin(),m_clients.cend(),[this](const auto &c){return !c || m_stopped.contains(c);}))emit stopped();
    });
}
void DocumentManager::configure(PaintCoreClient *initial,QObject *root,bool createInitialDocument) {
    if(m_initial || !initial || !root)return;
    m_initial=initial;
    if(auto *context=qmlContext(root))m_context=context->engine()->rootContext();
    if (auto *engine = qmlEngine(root); engine && !engine->imageProvider("recent"))
        engine->addImageProvider("recent", new RecentPreview);
    const auto settings = canvasSettings(initial);
    m_recentPaths = settings->value("home/recentFiles").toStringList();
    m_recentByDate = settings->value("Welcome/byDate", false).toBool();
    emit recentByDateChanged();
    emit recentFilesChanged();
    track(initial);
    // The initial client owns application services; normal startup has no document.
    // Explicit preview/benchmark hosts may adopt its existing canvas.
    if(createInitialDocument)activate(add(initial));
}
int DocumentManager::index(const QString &id) const {for(int i=0;i<m_documents.size();++i)if(m_documents[i].id==id)return i;return -1;}
PaintCoreClient *DocumentManager::openingClient() const {
    return m_opening.isEmpty()?nullptr:m_opening.first().client.data();
}
QString DocumentManager::add(PaintCoreClient *client) {
    const auto id=uid();m_documents.append({id,"main",client});
    auto &main=m_groups["main"];main.documents.append(id);main.active=id;
    emit documentsChanged();emit groupsChanged();return id;
}
PaintCoreClient *DocumentManager::client(const QString &id) const {const int at=index(id);return at<0?nullptr:m_documents[at].client.data();}
PaintCoreClient *DocumentManager::activeClient() const {auto *value=client(m_active);return value?value:m_initial.data();}
QVariantList DocumentManager::documents() const {
    QVariantList result;for(const auto &d:m_documents)if(d.client)result.append(QVariantMap{{"id",d.id},{"host",d.host},{"client",QVariant::fromValue(d.client.data())},{"title",d.client->documentName()},{"modified",d.client->modified()}});return result;
}
QVariantMap DocumentManager::group(const QString &host) const {
    const auto g=m_groups.value(host);return {{"id",host},{"documents",g.documents},{"active",g.active},{"x",g.geometry.x()},{"y",g.geometry.y()},{"width",g.geometry.width()},{"height",g.geometry.height()}};
}
QVariantList DocumentManager::windows() const {QVariantList result;for(auto it=m_groups.cbegin();it!=m_groups.cend();++it)if(it.key()!="main")result.append(group(it.key()));return result;}
bool DocumentManager::hasOtherView(const QString &id) const {
    auto *source = client(id);
    for (const auto &doc : m_documents)
        if (source && doc.client == source && doc.id != id) return true;
    return false;
}

void DocumentManager::newView() {
    const int at = index(m_active);
    auto *source = activeClient();
    if (at<0 || !source || m_interactionBlocked || source->drawing() || source->transformActive() ||
        source->liquifyActive() || source->adjustmentActive() || m_drag.active()) return;
    const QString host = m_documents[at].host;
    const QString id = uid();
    auto &tabs = m_groups[host].documents;
    tabs.insert(tabs.indexOf(m_active)+1,id);
    m_documents.insert(at+1,Document{id,host,source});
    activate(id);
    emit documentsChanged();
}

bool DocumentManager::activate(const QString &id) {
    auto *value=client(id);if(!value)return false;
    if(m_interactionBlocked && !m_active.isEmpty() && id!=m_active)return false;
    if(id==m_active && m_groups.value(m_documents[index(id)].host).active==id)return true;
    if(auto *old=client(m_active);old){if(old->drawing() || old->liquifyActive() || old->transformActive())return id==m_active;old->brushLibrary()->flushPersistence();}
    m_active=id;m_groups[m_documents[index(id)].host].active=id;
    if(m_context && m_context->contextProperty("PaintClient").value<QObject*>()!=value)m_context->setContextProperty("PaintClient",value);
    emit activeChanged();emit groupsChanged();return true;
}
QString DocumentManager::create(int width,int height,bool transparent,const QUrl &url) {
    if(m_quitting || !m_initial || width<1 || height<1 || width>1000000 || height>1000000)return {};
    if(auto *active=activeClient();active && (active->drawing() || active->liquifyActive() || active->transformActive()))return {};
    auto *origin=activeClient();if(!origin)origin=m_initial;
    auto *created=new PaintCoreClient(this,m_initial->settingsFile(),origin->brushCatalogConnection());track(created);
    const auto id=url.isEmpty()?add(created):uid();auto initialized=std::make_shared<bool>(false);
    connect(created,&PaintCoreClient::stateChanged,this,[created,width,height,transparent,url,initialized] {
        if(*initialized || !created->ready())return;
        *initialized=true;
        if(!url.isEmpty()){if(!created->openDocument(url))emit created->fileFinished(false);}
        else if(transparent)created->newTransparentDocument(width,height);else created->newDocument(width,height);
    });
    if(!url.isEmpty()) {
        m_opening.append(Document{id,"main",created,url});
        emit openingChanged();
        const auto completed=std::make_shared<bool>(false);
        connect(created,&PaintCoreClient::fileFinished,this,[this,id,created,completed](bool success) {
            if(*completed)return;
            *completed=true;
            m_opening.removeIf([&](const Document &d){return d.id==id;});
            emit openingChanged();
            if(m_quitting)return;
            if(!success){emit fileFailed(created->lastError());created->shutdown();return;}
            m_documents.append(Document{id,"main",created});
            auto &main=m_groups["main"];
            main.documents.append(id);
            if(main.active.isEmpty())main.active=id;
            activate(id);
            emit documentsChanged();emit groupsChanged();
        });
        return id;
    }
    activate(id);return id;
}
bool DocumentManager::pasteImage(bool newCanvas) {
    const auto *mime=QGuiApplication::clipboard()->mimeData();
    if(!mime || m_interactionBlocked || m_quitting)return false;
    if(mime->hasUrls()){
        const auto urls=mime->urls();
        if(urls.size()==1 && urls.first().isLocalFile()){
            const auto url=urls.first();
            const auto ext=QFileInfo(url.toLocalFile()).suffix().toLower();
            if(QStringList{"png","jpeg","jpg","webp"}.contains(ext))
                return newCanvas ? !openDocument(url).isEmpty() : activeClient() && activeClient()->placeImage(url);
        }
    }
    if(mime->hasFormat("image/png")){
        const auto image=QImage::fromData(mime->data("image/png"),"PNG");
        if(!image.isNull())return importImage(image,newCanvas);
    }
    return importImage(QGuiApplication::clipboard()->image(),newCanvas);
}

bool DocumentManager::dropImage(const QByteArray &bytes,bool newCanvas) {
    return importImage(QImage::fromData(bytes),newCanvas);
}

bool DocumentManager::importImage(const QImage &image,bool newCanvas) {
    if(m_interactionBlocked || m_quitting || image.isNull())return false;
    // The file worker owns the read asynchronously. Retain the PNG until completion.
    auto dir=std::make_shared<QTemporaryDir>();
    const auto path=dir->filePath(QStringLiteral("粘贴的图片.png"));
    if(!dir->isValid() || !image.save(path,"PNG",10)){
        emit fileFailed(QStringLiteral("无法暂存图片，请检查磁盘空间"));
        return false;
    }
    auto *target=newCanvas ? client(newDocument(image.width(),image.height(),true)) : activeClient();
    if(!target)return false;
    auto place=[target,dir,path] {
        if(!target->placeImage(QUrl::fromLocalFile(path)))return false;
        QObject::connect(target,&PaintCoreClient::fileFinished,target,[dir](bool){},Qt::SingleShotConnection);
        return true;
    };
    if(!newCanvas)return place();
    auto pending=std::make_shared<QMetaObject::Connection>();
    *pending=connect(target,&PaintCoreClient::stateChanged,target,[this,target,pending,place] {
        // Queued notifications already posted before disconnect can still arrive.
        if(!*pending || !target->ready())return;
        disconnect(*pending);
        *pending=QMetaObject::Connection{};
        if(!place())emit fileFailed(QStringLiteral("无法置入剪贴板图片"));
    },Qt::QueuedConnection);
    return true;
}

QSize DocumentManager::clipboardPixels() const {
    return QGuiApplication::clipboard()->image().size();
}
static std::unique_ptr<QSettings> canvasSettings(const PaintCoreClient *client) {
    if(client && !client->settingsFile().isEmpty())
        return std::make_unique<QSettings>(client->settingsFile(),QSettings::IniFormat);
    return std::make_unique<QSettings>(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse");
}
void DocumentManager::setRecentByDate(bool value) {
    if (m_recentByDate == value || !m_initial) return;
    m_recentByDate = value;
    canvasSettings(m_initial)->setValue("Welcome/byDate", value);
    emit recentByDateChanged();
}

QVariantList DocumentManager::recentFiles() const {
    QVariantList files;
    for (const auto &path : m_recentPaths) {
        const auto key = path.toUtf8().toBase64(QByteArray::Base64UrlEncoding | QByteArray::OmitTrailingEquals);
        files.append(QVariantMap{{"url", QUrl::fromLocalFile(path)}, {"path", QDir::toNativeSeparators(path)},
                                 {"modified", QFileInfo(path).lastModified().toMSecsSinceEpoch()},
                                 {"name", QFileInfo(path).fileName()}, {"preview", "image://recent/" + QString::fromLatin1(key)}});
    }
    return files;
}

void DocumentManager::updateRecent(const QUrl &url, bool visited) {
    if (!url.isLocalFile() || !m_initial) return;
    const auto path = QFileInfo(url.toLocalFile()).absoluteFilePath();
    m_recentPaths.removeIf([&](const QString &old) {
#ifdef Q_OS_WIN
        return old.compare(path, Qt::CaseInsensitive) == 0;
#else
        return old == path;
#endif
    });
    if (visited) m_recentPaths.prepend(path);
    canvasSettings(m_initial)->setValue("home/recentFiles", m_recentPaths);
    emit recentFilesChanged();
}

void DocumentManager::removeRecent(const QUrl &url) { updateRecent(url, false); }

bool DocumentManager::revealRecent(const QUrl &url) {
    if (!url.isLocalFile()) return false;
    const QFileInfo file(url.toLocalFile());
#ifdef Q_OS_WIN
    if (file.exists() && QProcess::startDetached("explorer.exe",
        {"/select,", QDir::toNativeSeparators(file.absoluteFilePath())})) return true;
#endif
    return file.absoluteDir().exists() && QDesktopServices::openUrl(QUrl::fromLocalFile(file.absolutePath()));
}

QString DocumentManager::presetData() const {
    return canvasSettings(m_initial)->value("canvas/presetsV1").toString();
}
bool DocumentManager::storePresetData(const QString &data) {
    auto settings=canvasSettings(m_initial);
    settings->setValue("canvas/presetsV1",data);
    settings->sync();
    return settings->status()==QSettings::NoError;
}
QString DocumentManager::newCanvas(int width,int height,bool transparent,const QString &name,int dpi,int bits) {
    if(dpi<1 || dpi>12000 || (bits!=8 && bits!=16 && bits!=32))return {};
    const auto id=newDocument(width,height,transparent);
    if(!id.isEmpty())client(id)->initializeCanvasMetadata(name.trimmed(),dpi,bits);
    return id;
}
QString DocumentManager::newDocument(int width,int height,bool transparent){return create(width,height,transparent,{});}
#include <QLockFile>
#include <QRegularExpression>
static bool isRecoveryName(const QString &key) {
    static const QRegularExpression pattern("^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}-[^/\\\\]+\\.dvs$");
    return pattern.match(key).hasMatch();
}

QVariantList DocumentManager::recoveryCopies() const {
    QVariantList result;
    const auto root = PaintCoreClient::recoveryDirectory();
    if (root.isEmpty()) return result;
    for (const auto &file : QDir(root).entryInfoList({"*.dvs"}, QDir::Files|QDir::NoSymLinks, QDir::Time)) {
        const auto key = file.fileName();
        if (!isRecoveryName(key)) continue;
        QLockFile lock(file.absoluteFilePath()+".lock");
        lock.setStaleLockTime(0);
        if (!lock.tryLock()) continue;
        result.append(QVariantMap{{"key",key},{"name",key.sliced(37).chopped(4)},
            {"time",file.lastModified().toString("yyyy-MM-dd HH:mm:ss")}});
    }
    return result;
}

bool DocumentManager::resolveRecovery(const QString &key, bool restore) {
    const auto root = PaintCoreClient::recoveryDirectory();
    if (root.isEmpty() || !isRecoveryName(key)) return false;
    const auto path = QDir(root).filePath(key);
    auto lock = std::make_shared<QLockFile>(path+".lock");
    lock->setStaleLockTime(0);
    if (!lock->tryLock() || !QFileInfo(path).isFile() || QFileInfo(path).isSymLink()) return false;
    if (!restore) return QFile::remove(path);
    const auto id = create(1,1,true,QUrl::fromLocalFile(path));
    auto *target = client(id);
    if (!target) return false;
    target->adoptRecovery(path,key.sliced(37).chopped(4),std::move(lock));
    return true;
}

QString DocumentManager::openDocument(const QUrl &url) {
    if (url.isEmpty() || m_quitting) return {};
    const QFileInfo requested(url.toLocalFile());
    for(const auto &pending:std::as_const(m_opening))
        if(QFileInfo(pending.openingUrl.toLocalFile())==requested)return pending.id;
    for (const auto &doc : std::as_const(m_documents)) {
        if (!doc.client) continue;
        const bool opening = !doc.openingUrl.isEmpty();
        const auto source = opening ? doc.openingUrl : doc.client->sourceUrl();
        if (!source.isLocalFile()) continue;
        const QFileInfo existing(source.toLocalFile());
        if (existing.absoluteFilePath() != requested.absoluteFilePath() && existing != requested) continue;
        const auto id = doc.id;
        const auto host = doc.host;
        if (!activate(id)) return {};
        if (!opening) updateRecent(source, true);
        emit focusHostRequested(host);
        return id;
    }
    return create(960,640,false,url);
}
bool DocumentManager::moveDocument(const QString &id,const QString &host) {
    const int at=index(id);if(at<0 || !m_groups.contains(host) || (m_documents[at].client->drawing() || m_documents[at].client->liquifyActive() || m_documents[at].client->transformActive()))return false;
    if(auto *active=activeClient();active && (active->drawing() || active->liquifyActive() || active->transformActive()))return false;
    const auto old=m_documents[at].host;if(old==host){activate(id);return true;}
    auto &source=m_groups[old];source.documents.removeAll(id);
    if(source.active==id)source.active=source.documents.value(0);
    if(source.documents.isEmpty() && old!="main")m_groups.remove(old);
    auto &target=m_groups[host];target.documents.append(id);target.active=id;m_documents[at].host=host;
    emit documentsChanged();emit groupsChanged();activate(id);return true;
}
void DocumentManager::floatDocument(const QString &id) {
    if(m_interactionBlocked || !client(id) || (client(id)->drawing() || client(id)->liquifyActive() || client(id)->transformActive()))return;
    if(auto *active=activeClient();active && (active->drawing() || active->liquifyActive() || active->transformActive()))return;
    const auto host=uid();m_groups.insert(host,{});
    auto &geometry=m_groups[host].geometry;geometry.moveTopLeft(QCursor::pos()-QPoint(24,12));
    if(auto *screen=QGuiApplication::screenAt(QCursor::pos()))geometry.moveTopLeft(screen->availableGeometry().topLeft()+QPoint(40,40));
    moveDocument(id,host);
}
void DocumentManager::returnWindow(const QString &host){const auto ids=m_groups.value(host).documents;for(const auto &id:ids)moveDocument(id,"main");}
void DocumentManager::requestClose(const QString &id){if(!m_interactionBlocked && client(id))emit closeRequested(id);}
bool DocumentManager::closeDocument(const QString &id,bool discard) {
    const int at=index(id);if(at<0)return false;auto *value=m_documents[at].client.data();
    const bool shared=hasOtherView(id);
    if(!value || value->drawing() || value->liquifyActive() || value->transformActive() || (!shared && !discard && (value->modified() || value->fileBusy())))return false;
    value->brushLibrary()->flushPersistence();
    const auto host=m_documents[at].host;auto &g=m_groups[host];g.documents.removeAll(id);if(g.active==id)g.active=g.documents.value(0);
    if(g.documents.isEmpty() && host!="main")m_groups.remove(host);m_documents.removeAt(at);
    if(m_active==id){m_active.clear();if(!m_documents.isEmpty())activate(m_groups.value(host).documents.isEmpty()?m_documents.last().id:m_groups.value(host).active);else {if(m_context)m_context->setContextProperty("PaintClient",m_initial.data());emit activeChanged();}}
    emit documentsChanged();emit groupsChanged();if(!shared){value->discardRecoveryOnClose();value->shutdown();}return true;
}
void DocumentManager::shutdown() {
    if(m_quitting)return;
    if(auto *active=activeClient())active->brushLibrary()->flushPersistence();
    m_quitting=true;m_drag.finish(true);
    for(const auto &c:m_clients)if(c && !m_stopped.contains(c))c->shutdown();
    if(std::all_of(m_clients.cbegin(),m_clients.cend(),[this](const auto &c){return !c || m_stopped.contains(c);}))emit stopped();
}
void DocumentManager::updateGeometry(const QString &host,int x,int y,int width,int height){if(host!="main" && m_groups.contains(host))m_groups[host].geometry=QRect(x,y,std::clamp(width,320,4000),std::clamp(height,200,3000));}
void DocumentManager::registerTarget(const QString &host,QQuickItem *item){m_targets[host]=item;}
void DocumentManager::beginDrag(const QString &id,bool whole) {
    const int at=index(id);if(at<0 || m_interactionBlocked || m_drag.active() || !m_dragHost.isEmpty() || (m_documents[at].client->drawing() || m_documents[at].client->liquifyActive() || m_documents[at].client->transformActive()))return;
    if(auto *active=activeClient();active && (active->drawing() || active->liquifyActive() || active->transformActive()))return;
    m_dragGroups=m_groups;m_dragDocuments=m_documents;
    auto host=m_documents[at].host;
    if(host=="main" || !whole) {floatDocument(id);host=m_documents[index(id)].host;}
    m_dragHost=host;
    const auto cursor=QCursor::pos();
    QTimer::singleShot(0,this,[this,host,cursor] {
        for(auto *window:QGuiApplication::allWindows())if(window->objectName()=="documentWindow:"+host) {
            auto offset=m_dragGroups.contains(host)?cursor-m_dragGroups.value(host).geometry.topLeft():QPoint(24,12);
            if(window->visibility()==QWindow::Maximized){
                const double fraction=double(cursor.x()-window->x())/qMax(1,window->width());
                window->showNormal();
                offset=QPoint(qBound(12,qRound(fraction*window->width()),qMax(12,window->width()-112)),12);
            }
            m_drag.start(window,cursor,offset,QGuiApplication::mouseButtons().testFlag(Qt::LeftButton));break;
        }
    });
}


// Share the composited canvas readback across all outputs for this document.
// Capture the alpha-bearing paint item alone. The output draws the same
// checkerboard once, after scaling both live strokes and committed frames.
struct DocumentManager::LiveCapture : QEnableSharedFromThis<LiveCapture> {
    QSharedPointer<QQuickItemGrabResult> pending;
    QImage visible, combined;
    QRectF area;
    qint64 baseKey = 0;
    quint64 sequence = 0;
    QPointer<QQuickItem> owner, view;

    void sample(QQuickItem *item, const QRectF &region, bool editing) {
        if (!editing || item!=owner) {
            ++sequence;
            pending.reset();
            visible = combined = {};
            owner = item;
        }
        if (!editing || pending ||
            !item->isVisible() || !item->window() || !item->window()->isExposed() ||
            region.isEmpty() || !item->parentItem()) return;
        const QRectF document = item->property("documentRect").toRectF();
        if (document.isEmpty()) return;
        const QSizeF extent(item->width(),item->height());
        if (extent.isEmpty()) return;
        const QSize native = (extent*item->window()->effectiveDevicePixelRatio()).toSize();
        const QSize pixels = native.boundedTo(native.scaled(8192,8192,Qt::KeepAspectRatio));
        pending = item->grabToImage(pixels);
        if (!pending) return;
        const auto ticket = ++sequence;
        QObject::connect(pending.data(),&QQuickItemGrabResult::ready,item,
            [this,weak=sharedFromThis().toWeakRef(),ticket,document,extent,region] {
                const auto keepAlive = weak.toStrongRef();
                if (!keepAlive || ticket!=sequence || !pending) return;
                auto result = std::exchange(pending, QSharedPointer<QQuickItemGrabResult>());
                const QImage image = result->image();
                if (image.isNull()) return;
                const QRect crop = QTransform::fromScale(image.width()/extent.width(),image.height()/extent.height())
                    .mapRect(document).toAlignedRect().intersected(image.rect());
                if (crop.isEmpty()) return;
                visible = image.copy(crop);
                visible.setDevicePixelRatio(1);
                area = region;
                combined = {};
            },Qt::QueuedConnection);
    }

    QImage compose(const QImage &base, const QRect &target) {
        if (visible.isNull()) return base;
        if (combined.isNull() || baseKey!=base.cacheKey()) {
            combined = base.convertToFormat(QImage::Format_RGBA8888_Premultiplied);
            combined.setDevicePixelRatio(1);
            QPainter painter(&combined);
            painter.setRenderHint(QPainter::SmoothPixmapTransform);
            // Erased pixels must replace the previous opaque pixels too.
            painter.setCompositionMode(QPainter::CompositionMode_Source);
            painter.drawImage(target,visible);
            baseKey = base.cacheKey();
        }
        return combined;
    }
};

void DocumentManager::bindOutputView(const QString &id,QQuickItem *view) {
    if (auto *c=client(id)) static_cast<Replay*>(c->replay())->bind(view);
    if (auto capture=m_captures.value(client(id))) capture->view=view;
}

QVariantList DocumentManager::liveOutputs() const {
    QVariantList outputs;
    for (auto *p : m_outputs) {
        QVariantMap item;
        for (auto key : {"id","name","overview","percent","fps","stopping"})
            item.insert(QString::fromLatin1(key),p->property(key));
        item.insert(QStringLiteral("pid"),p->processId());
        outputs.append(item);
    }
    return outputs;
}

void DocumentManager::updateOutputSize(PaintCoreClient *source) {
    QSize size;
    for (auto *p : m_outputs)
        if (p->property("source").value<PaintCoreClient*>() == source)
            size = size.expandedTo(p->property("size").toSize());
    if (size.isEmpty()) m_captures.remove(source);
    source->setLiveOutputSize(size);
}

void DocumentManager::stopLive(int id) {
    if (auto *p = m_outputs.value(id)) {
        p->setProperty("stopping",true);
        p->closeWriteChannel();
        emit liveChanged();
    }
}

void DocumentManager::setLiveOverview(int id, bool overview) {
    if (auto *p = m_outputs.value(id)) {
        p->setProperty("overview",overview);
        emit liveChanged();
    }
}


void DocumentManager::setLiveFps(int id,int fps) {
    auto *process = m_outputs.value(id);
    if (!process || fps<1 || fps>1000) return;
    process->setProperty("fps",fps);
    if (auto *timer=process->findChild<QChronoTimer*>())
        timer->setInterval(std::chrono::nanoseconds(1000000000LL/fps));
    emit liveChanged();
}

bool DocumentManager::startLive(QQuickItem *canvas, int percent, bool overview, int fps, bool navigator) {
    if (fps<1 || fps>1000) return false;
    QPointer<PaintCoreClient> source = activeClient();
    if (!source || !canvas || percent < 1 || percent > 100) return false;
    const QSize doc(source->documentWidth(),source->documentHeight());
    const QSize size = (doc * (percent/100.)).expandedTo(QSize(1,1));
    if (size.width()>16384 || size.height()>16384) {
        emit fileFailed(QStringLiteral("输出超过 D3D11 纹理尺寸，请降低输出比例"));
        return false;
    }
    auto *p = new QProcess(this);
    const int id = ++m_nextOutput;
    m_outputs.insert(id,p);
    const QString name = source->documentName()+QStringLiteral(" · #%1").arg(id);
    p->setProperty("id",id);
    p->setProperty("name",name);
    p->setProperty("percent",percent);
    p->setProperty("fps",fps);
    p->setProperty("size",size);
    p->setProperty("source",QVariant::fromValue(source.data()));
    p->setProperty("overview",overview);
    p->setProperty("navigator",navigator);
    p->setProperty("stopping",false);
    auto env = QProcessEnvironment::systemEnvironment();
    env.insert(QStringLiteral("DRAWVERSE_TITLE"),QStringLiteral("drawVerseLive.exe - ")+name);
    p->setProcessEnvironment(env);
    connect(p,&QProcess::started,this,&DocumentManager::liveChanged);
    auto finish = [this,p,source,id](bool failed) {
        if (!m_outputs.remove(id)) return;
        if (source) updateOutputSize(source);
        emit liveChanged();
        if (failed && !p->property("stopping").toBool())
            emit fileFailed(QStringLiteral("直播输出失败，请检查 drawVerseLive.exe 和显卡，或降低输出比例"));
        p->deleteLater();
    };
    connect(p,&QProcess::finished,this,[finish](int code,QProcess::ExitStatus status){
        finish(code!=0 || status!=QProcess::NormalExit);
    });
    connect(p,&QProcess::errorOccurred,this,[finish](QProcess::ProcessError error){
        if (error==QProcess::FailedToStart) finish(true);
    });
    auto &shared = m_captures[source.data()];
    if (!shared) {
        shared = QSharedPointer<LiveCapture>::create();
        connect(source.data(),&QObject::destroyed,this,[this,key=source.data()]{m_captures.remove(key);});
    }
    shared->view=canvas;
    auto *timer = new QChronoTimer(p);
    connect(timer,&QChronoTimer::timeout,this,[this,p,source,id,capture=shared,doc,
            waiting=false,lastKey=qint64(0),lastView=QRect(),lastOverview=false,lastFps=0]() mutable {
        if (!m_outputs.contains(id) || p->property("stopping").toBool()) return;
        if (!source || !capture->view || source->closing() ||
            doc!=QSize(source->documentWidth(),source->documentHeight())) {
            stopLive(id);
            return;
        }
        if (p->state()!=QProcess::Running || (waiting && !p->bytesAvailable())) return;
        if (waiting) { p->readAll(); waiting=false; }
        const auto &base = source->frame(1);
        if (base.isNull() || doc.isEmpty()) return;
        auto *current = capture->view.data();
        QRectF area = current->property("visibleDocumentRect").toRectF();
        // Hold the last complete frame throughout non-stroke previews and their commit.
        if (source->adjustmentActive() || source->adjustmentBusy() || source->transformActive() ||
            source->transformBusy() || source->liquifyActive() || source->liquifyBusy() ||
            source->layerMoveActive()) {
            capture->sample(current,area,false);
            return;
        }
        const bool editing = source->drawing() && !source->selectionTool() && !source->bucketTool()
            && !source->eyedropperTool() && !source->moveTool();
        if (source->drawing() && !editing) return;
        // Never replace a live stroke with an older overview during publication.
        if (!editing && !source->committedOverviewReady()) return;
        capture->sample(current,area,editing);
        if (editing && capture->visible.isNull() && capture->pending && lastKey) return;
        const bool nav = p->property("overview").toBool();
        if (!capture->visible.isNull()) area = capture->area;
        QRect region = QTransform::fromScale(double(base.width())/doc.width(),
            double(base.height())/doc.height()).mapRect(area).toAlignedRect();
        const QImage frame = capture->compose(base,region);
        // An empty viewport suppresses only the overlay in overview mode.
        // Keep the actual region above for compositing live brush updates.
        if(nav && !p->property("navigator").toBool())region=QRect();
        if (frame.cacheKey()==lastKey && region==lastView && nav==lastOverview && lastFps==p->property("fps").toInt()) return;
        const bool changed = frame.cacheKey()!=lastKey;
        const QImage image = changed ? frame.convertToFormat(QImage::Format_RGBA8888_Premultiplied) : QImage();
        if (changed && image.isNull()) { stopLive(id); return; }
        const qint32 header[] = {image.width(),image.height(),region.x(),region.y(),region.width(),region.height(),nav,p->property("fps").toInt()};
        if (p->write(reinterpret_cast<const char *>(header),sizeof header)!=sizeof header ||
            (changed && p->write(reinterpret_cast<const char *>(image.constBits()),image.sizeInBytes())!=image.sizeInBytes())) {
            stopLive(id);
            return;
        }
        waiting=true;
        lastKey=frame.cacheKey();
        lastView=region;
        lastOverview=nav;
        lastFps=header[7];
    });
    updateOutputSize(source);
    emit liveChanged();
    p->start(QCoreApplication::applicationDirPath()+QStringLiteral("/drawVerseLive.exe"),
             QStringList{QString::number(size.width()),QString::number(size.height())});
    timer->setTimerType(Qt::PreciseTimer);
    timer->setInterval(std::chrono::nanoseconds(1000000000LL/fps));
    timer->start();
    return true;
}
