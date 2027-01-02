#pragma once
#include <QProcess>
#include <QSize>
#include "engine/PaintCoreClient.h"
#include "platform/WindowDrag.h"
#include <QPointer>
#include <QQuickItem>
#include <QQmlContext>
#include <QMap>

class DocumentManager : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantList liveOutputs READ liveOutputs NOTIFY liveChanged)
    struct LiveCapture;
    QMap<PaintCoreClient*,QSharedPointer<LiveCapture>> m_captures;
    QMap<int,QProcess*> m_outputs;
    int m_nextOutput = 0;
    void updateOutputSize(PaintCoreClient *source);
    Q_PROPERTY(QVariantList documents READ documents NOTIFY documentsChanged)
    Q_PROPERTY(QVariantList windows READ windows NOTIFY groupsChanged)
    Q_PROPERTY(QString activeId READ activeId NOTIFY activeChanged)
    Q_PROPERTY(PaintCoreClient* openingClient READ openingClient NOTIFY openingChanged)
    Q_PROPERTY(PaintCoreClient* activeClient READ activeClient NOTIFY activeChanged)
    Q_PROPERTY(QString dragTarget READ dragTarget NOTIFY dragChanged)
    Q_PROPERTY(bool dragging READ dragging NOTIFY dragChanged)
    Q_PROPERTY(bool interactionBlocked MEMBER m_interactionBlocked)
    Q_PROPERTY(QVariantList recentFiles READ recentFiles NOTIFY recentFilesChanged)
    Q_PROPERTY(bool recentByDate READ recentByDate WRITE setRecentByDate NOTIFY recentByDateChanged)
public:
    bool recentByDate() const { return m_recentByDate; }
    void setRecentByDate(bool value);
    QVariantList recentFiles() const;
    Q_INVOKABLE void removeRecent(const QUrl &url);
    Q_INVOKABLE bool revealRecent(const QUrl &url);
    explicit DocumentManager(QObject *parent=nullptr);
    Q_INVOKABLE void configure(PaintCoreClient *initial,QObject *root,bool createInitialDocument=false);
    Q_INVOKABLE QVariantList recoveryCopies() const;
    Q_INVOKABLE bool resolveRecovery(const QString &key, bool restore);
    QVariantList documents() const;
    QVariantList windows() const;
    QString activeId() const {return m_active;}
    PaintCoreClient *activeClient() const;
    PaintCoreClient *openingClient() const;
    QVariantList liveOutputs() const;
    Q_INVOKABLE bool startLive(QQuickItem *canvas, int percent, bool overview, int fps, bool navigator=true);
    Q_INVOKABLE void setLiveFps(int id,int fps);
    Q_INVOKABLE void stopLive(int id);
    Q_INVOKABLE void setLiveOverview(int id, bool overview);
    QString dragTarget() const {return m_dragTarget;}
    bool dragging() const {return m_drag.active();}
    Q_INVOKABLE QVariantMap group(const QString &host) const;
    Q_INVOKABLE PaintCoreClient *client(const QString &id) const;
    Q_INVOKABLE void newView();
    Q_INVOKABLE bool hasOtherView(const QString &id) const;
    Q_INVOKABLE void bindOutputView(const QString &id,QQuickItem *view);
    Q_INVOKABLE bool activate(const QString &id);
    Q_INVOKABLE QSize clipboardPixels() const;
    Q_INVOKABLE bool pasteImage(bool newCanvas);
    Q_INVOKABLE bool dropImage(const QByteArray &bytes,bool newCanvas);
    Q_INVOKABLE QString presetData() const;
    Q_INVOKABLE bool storePresetData(const QString &data);
    Q_INVOKABLE QString newCanvas(int width,int height,bool transparent,const QString &name,int dpi,int bits=32);
    Q_INVOKABLE QString newDocument(int width,int height,bool transparent=false);
    Q_INVOKABLE QString openDocument(const QUrl &url);
    Q_INVOKABLE bool moveDocument(const QString &id,const QString &host);
    Q_INVOKABLE void floatDocument(const QString &id);
    Q_INVOKABLE void returnWindow(const QString &host);
    Q_INVOKABLE void requestClose(const QString &id);
    Q_INVOKABLE bool closeDocument(const QString &id,bool discard=false);
    Q_INVOKABLE void shutdown();
    Q_INVOKABLE void updateGeometry(const QString &host,int x,int y,int width,int height);
    Q_INVOKABLE void registerTarget(const QString &host,QQuickItem *item);
    Q_INVOKABLE void beginDrag(const QString &id,bool whole=false);
signals:
    void liveChanged();
    void recentFilesChanged();
    void focusHostRequested(const QString &host);
    void recentByDateChanged();
    void documentsChanged();
    void openingChanged();
    void groupsChanged();
    void activeChanged();
    void dragChanged();
    void closeRequested(QString id);
    void fileFailed(QString message);
    void stopped();
private:
    QStringList m_recentPaths;
    bool m_recentByDate = false;
    void updateRecent(const QUrl &url, bool visited);
    struct Document {QString id,host;QPointer<PaintCoreClient> client;QUrl openingUrl{};};
    struct Group {QStringList documents;QString active;QRect geometry{100,100,900,650};};
    QList<Document> m_documents,m_opening;
    QMap<QString,Group> m_groups;
    QList<QPointer<PaintCoreClient>> m_clients;
    QSet<PaintCoreClient*> m_stopped;
    QPointer<PaintCoreClient> m_initial;
    QPointer<PaintCoreClient> m_brushPreferenceWriter;
    QByteArray m_brushPreferenceState;
    QPointer<QQmlContext> m_context;
    QMap<QString,QPointer<QQuickItem>> m_targets;
    QString m_active,m_dragTarget,m_dragHost;
    QMap<QString,Group> m_dragGroups;
    QList<Document> m_dragDocuments;
    WindowDrag m_drag;
    bool m_quitting=false;
    bool m_syncProgressDelay=false;
    bool importImage(const QImage &image,bool newCanvas);
    bool m_interactionBlocked=false;
    int index(const QString &id) const;
    QString add(PaintCoreClient *client);
    QString create(int width,int height,bool transparent,const QUrl &url);
    void track(PaintCoreClient *client);
};
