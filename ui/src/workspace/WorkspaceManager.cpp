#include "workspace/WorkspaceManager.h"
#include "platform/DeveloperConsole.h"
#include "platform/UiScale.h"
#include "platform/TabletInput.h"
#include <QGuiApplication>
#include <QScreen>
#include <QWindow>
#include <QCursor>
#include <QCoreApplication>
#include <QMimeData>
#include <QJsonDocument>
#include <QJsonArray>
#include <QJsonObject>
#include <QSettings>
#include <QUuid>
#include <QMouseEvent>
#include <QTouchEvent>
#include <QTabletEvent>
#include <QKeyEvent>
#include <QSet>
#include <QDropEvent>
#include <QQuickItem>
#include <QQuickWindow>
#include <QTimer>
#include <functional>
#include <algorithm>
#ifdef Q_OS_WIN
#include <QtCore/qt_windows.h>
#endif

namespace { QString newId() { return QUuid::createUuid().toString(QUuid::WithoutBraces); } }
bool WorkspaceManager::developerConsole() const {
    QSettings settings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse");
    if(m_settingsFile.isEmpty())return settings.value("developer/console",false).toBool();
    QSettings file(m_settingsFile,QSettings::IniFormat);
    return file.value("developer/console",false).toBool();
}
bool WorkspaceManager::applyDeveloperConsole() const {
    return setDeveloperConsoleVisible(developerConsole());
}
void WorkspaceManager::setDeveloperConsole(bool enabled) {
    if(enabled==developerConsole())return;
    // Offscreen tests persist the setting without changing the test runner's terminal.
    if(windowsWindowFrames() && !setDeveloperConsoleVisible(enabled))return;
    QSettings settings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse");
    if(m_settingsFile.isEmpty()) {settings.setValue("developer/console",enabled);settings.sync();}
    else {QSettings file(m_settingsFile,QSettings::IniFormat);file.setValue("developer/console",enabled);file.sync();}
    emit developerConsoleChanged();
}
bool WorkspaceManager::windowsWindowFrames() const {
    return QGuiApplication::platformName()==QStringLiteral("windows");
}
QRect WorkspaceManager::availableScreenGeometry(QWindow *window) const {
    auto *screen=window?window->screen():QGuiApplication::primaryScreen();
    return screen?screen->availableGeometry():QRect{};
}
void WorkspaceManager::playWarningSound() {
#ifdef Q_OS_WIN
    ::MessageBeep(MB_ICONEXCLAMATION);
#endif
}

int WorkspaceManager::interfaceScale() const { return uiPercent(m_settingsFile); }
void WorkspaceManager::setInterfaceScale(int percent) {
    if(percent<100 || percent>175 || percent==interfaceScale())return;
    if(m_settingsFile.isEmpty())
        QSettings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse").setValue("interface/scalePercent",percent);
    else
        QSettings(m_settingsFile,QSettings::IniFormat).setValue("interface/scalePercent",percent);
    emit interfaceScaleChanged();
}
QStringList WorkspaceManager::favoriteFonts() const {
    if(m_settingsFile.isEmpty())
        return QSettings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse").value("text/favorites").toStringList();
    return QSettings(m_settingsFile,QSettings::IniFormat).value("text/favorites").toStringList();
}
void WorkspaceManager::setFavoriteFonts(const QStringList &fonts) {
    if(m_settingsFile.isEmpty())
        QSettings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse").setValue("text/favorites",fonts);
    else
        QSettings(m_settingsFile,QSettings::IniFormat).setValue("text/favorites",fonts);
}
void WorkspaceManager::watchMenuWindow(QWindow *window,bool visible) {
    if(window && window!=m_glassWindow && window->objectName()!="mainWindow")window->setProperty("drawverseMenuOpen",visible);
    m_menuWindows.removeAll(nullptr);
    if(visible && window && window!=m_glassWindow && window->objectName()!="mainWindow" && !m_menuWindows.contains(window))m_menuWindows.append(window);
    else if(!visible)m_menuWindows.removeAll(window);
}
void WorkspaceManager::promoteMenuWindow(QQuickItem *content) {
    auto *window=content?content->window():nullptr;
    if(!window || window==m_glassWindow || window->objectName()=="mainWindow")return;
#ifdef Q_OS_WIN
    if(windowsWindowFrames()) {SetWindowPos(reinterpret_cast<HWND>(window->winId()),HWND_TOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);return;}
#endif
    window->setFlag(Qt::WindowStaysOnTopHint);window->raise();
}
void WorkspaceManager::watchPanelFlyout(QWindow *window,QQuickItem *owner,bool visible) {
    Q_UNUSED(owner);
    m_panelFlyouts.removeAll(nullptr);
    if(visible) {
        if(window && !m_panelFlyouts.contains(window))m_panelFlyouts.append(window);
    } else m_panelFlyouts.removeAll(window);
}
QVariantMap WorkspaceManager::panelView(const QString &panel) const {
    const auto it=m_panelViews.constFind(panel);if(it==m_panelViews.cend())return {};
    return {{"width",it->size.width()},{"height",it->size.height()},{"offset",it->offset}};
}
void WorkspaceManager::updatePanelView(const QString &panel,int width,int height,int offset) {
    if(!m_panels.contains(panel) || width<60 || width>3000 || height<60 || height>2000 || std::abs(qint64(offset))>4000)return;
    m_panelViews.insert(panel,{{width,height},offset});
}
bool WorkspaceManager::isIconGroup(const QString &group) const {
    const int at=index(group);
    return at>=0 && (m_iconGroups.contains(group) || (m_groups[at].location=="left" && m_leftCollapsed) || (m_groups[at].location=="right" && m_rightCollapsed));
}
bool WorkspaceManager::setWindowCornerRadius(QWindow *window,int radius) {
#ifdef Q_OS_WIN
    if(!window || QGuiApplication::platformName()!=QStringLiteral("windows")) return false;
    const auto handle=reinterpret_cast<HWND>(window->winId());
    if(window==m_glassWindow)m_menuBlur.setRadius(radius);
    // An iconic HWND has a tiny shell rectangle; applying a region there breaks
    // its restore placement and can leave only the Windows minimized caption.
    if(IsIconic(handle) || window->visibility()==QWindow::Minimized)return false;
    if(radius<=0) return SetWindowRgn(handle,nullptr,TRUE)!=0;
    RECT bounds{};
    if(!GetWindowRect(handle,&bounds)) return false;
    const int diameter=qRound(2*std::clamp(radius,0,64)*window->devicePixelRatio());
    // Clip the Qt surface in physical window coordinates; the separate
    // backdrop visual owns the actual blur clip.
    const auto region=CreateRoundRectRgn(0,0,bounds.right-bounds.left+1,bounds.bottom-bounds.top+1,diameter,diameter);
    if(!region) return false;
    if(SetWindowRgn(handle,region,TRUE)!=0) return true; // Windows owns region now.
    DeleteObject(region);
    return false;
#else
    Q_UNUSED(window); Q_UNUSED(radius);
    return false;
#endif
}
bool WorkspaceManager::setMenuBarBlur(QWindow *window,bool enabled,int height) {
#ifdef Q_OS_WIN
    if(!window || QGuiApplication::platformName()!=QStringLiteral("windows")) return false;
    m_glassWindow=window;m_glassHandle=window->winId();
    return m_menuBlur.setEnabled(window,enabled,height);
#else
    Q_UNUSED(window); Q_UNUSED(enabled);Q_UNUSED(height);
    return false;
#endif
}
WorkspaceManager::WorkspaceManager(const QString &settingsFile, QObject *parent) : QObject(parent), m_settingsFile(settingsFile),m_windowDrag(this) {
    m_panelOptions=m_settingsFile.isEmpty()
        ? QSettings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse").value("panelOptions").toMap()
        : QSettings(m_settingsFile,QSettings::IniFormat).value("panelOptions").toMap();
    qApp->installEventFilter(this);
    qApp->installNativeEventFilter(this);
    connect(&m_windowDrag,&WindowDrag::moved,this,[this](QPoint global,bool suppressed) {
        updateDragTarget(global,suppressed);
    });
    connect(&m_windowDrag,&WindowDrag::finished,this,[this](bool cancelled) {
        m_pointerButtons&=~Qt::MouseButtons(Qt::LeftButton);
        const auto target=m_dragTarget,placement=m_dragPlacement,host=m_dragHost;const auto moving=m_dragGroups;const auto beforePanel=m_dragBeforePanel;const bool flyoutMerge=m_dragFlyoutMerge;
        m_dragHost.clear();m_dragGroups.clear();m_dragTarget.clear();m_dragPlacement.clear();m_dragBeforePanel.clear();m_dragFlyoutMerge=false;m_dockingSuppressed=false;emit dragModifiersChanged();
        if(cancelled){m_docks=m_beforeDocks;m_windowGeometry=m_beforeWindows;m_groups=m_beforeGroups;m_iconGroups=m_beforeIcons;m_retainedHeights=m_beforeRetainedHeights;m_retainedWidths=m_beforeRetainedWidths;syncToolsLocation();emit groupsChanged();return;}
        if(target.isEmpty())return;
        if(target.startsWith("__workspace_")) {
            const auto side=target.endsWith("left")?QStringLiteral("left"):QStringLiteral("right");
            if(dockColumn(host,side,{},placement))return;
            QString previous;
            for(const auto &id:moving){dockPayload(payload(id,{},true),side,previous,"after");previous=id;}
            return;
        }
        if(placement.startsWith("column-") && dockColumn(host,groupDefinition(target).value("location").toString(),target,placement))return;
        QString previous=target;
        for(const auto &id:moving) {
            const auto location=groupDefinition(previous).value("location").toString();
            const auto mode=(flyoutMerge || id==moving.first())?placement:QStringLiteral("after");
            dockPayload(payload(id,{},true),location,previous,mode,mode=="merge"?beforePanel:QString());
            if(mode!="merge")previous=id;
        }
    });
    connect(&m_titleDrag,&WindowDrag::finished,this,[this]{m_pointerButtons&=~Qt::MouseButtons(Qt::LeftButton);});
    resetLayout(); restoreLayout();
}
WorkspaceManager::~WorkspaceManager() {
    qApp->removeNativeEventFilter(this);
}
bool WorkspaceManager::nativeEventFilter(const QByteArray &eventType,void *message,qintptr *result) {
#ifdef Q_OS_WIN
    if(eventType!="windows_generic_MSG" || !m_glassWindow)return false;
    const auto *msg=static_cast<MSG*>(message);
    if(reinterpret_cast<quintptr>(msg->hwnd)!=m_glassHandle)return false;
    if(msg->message==WM_SYSCOMMAND && (msg->wParam&0xfff0)==SC_MOVE &&
       m_glassWindow->visibility()==QWindow::FullScreen) {if(result)*result=0;return true;}
    if((msg->message==WM_SYSCOMMAND && (msg->wParam&0xfff0)==SC_MINIMIZE) ||
       (msg->message==WM_WINDOWPOSCHANGING && (reinterpret_cast<WINDOWPOS*>(msg->lParam)->flags&SWP_HIDEWINDOW)) ||
       (msg->message==WM_SIZE && msg->wParam==SIZE_MINIMIZED) || (msg->message==WM_SHOWWINDOW && !msg->wParam))m_menuBlur.hide();
    else if(msg->message==WM_WINDOWPOSCHANGED || msg->message==WM_SIZE || msg->message==WM_ACTIVATE || msg->message==WM_DPICHANGED)m_menuBlur.sync();
    // DefWindowProc paints an iconic caption into even a frameless alpha
    // surface during minimize/restore. DWM keeps those pixels behind our menu.
    // The QML title bar owns this window's entire non-client presentation.
    if(msg->message==WM_NCPAINT || msg->message==WM_NCCALCSIZE) {if(result)*result=0;return true;}
    if(msg->message==WM_NCACTIVATE) {if(result)*result=TRUE;return true;}
#else
    Q_UNUSED(eventType);Q_UNUSED(message);Q_UNUSED(result);
#endif
    return false;
}
void WorkspaceManager::updateDragTarget(QPoint global,bool suppressed) {
    QString target,placement,beforePanel;QRectF preview; qreal best=25;bool flyoutMerge=false;
    auto *moving=m_windowDrag.window();
    const auto exposed=[&](QWindow *window,QPointF point,bool workspace) {
#ifdef Q_OS_WIN
        // The workspace is the outer frame: a docked pane sitting against its edge must not
        // shadow the column target, or only the first snapped floating window would ever land.
        if(!workspace && QGuiApplication::platformName()=="windows") {
            const auto all=QGuiApplication::allWindows();
            // Overlay windows (window outline, dock hint, menu blur) are topmost but input
            // transparent; they cover the whole workspace and must not shadow the real target.
            for(auto handle=GetTopWindow(nullptr);handle;handle=GetWindow(handle,GW_HWNDNEXT))
                for(auto *w:all)if(w!=moving && w->isVisible() && w->visibility()!=QWindow::Minimized &&
                    !w->flags().testFlag(Qt::WindowTransparentForInput) && reinterpret_cast<HWND>(w->winId())==handle && w->geometry().contains(point.toPoint()))return w==window;
        }
#endif
        Q_UNUSED(window); Q_UNUSED(point); Q_UNUSED(workspace); return true;
    };
    const auto consider=[&](const QString &id,QQuickItem *item,bool workspace,QRectF columnArea=QRectF(),bool flyout=false) {
        if(!item || !item->isVisible() || !item->window() || !item->window()->isVisible() || item->window()->visibility()==QWindow::Minimized)return;
        const bool wholeColumn=!columnArea.isEmpty();
        const QRectF area=wholeColumn?columnArea:QRectF(item->mapToGlobal({0,0}),QSizeF(item->width(),item->height()));
        if(flyout) {
            if(best>0 && area.contains(global) && !m_dragGroups.contains("__toolstrip") && exposed(item->window(),global,false)) {
                target=id;placement="merge";preview=area;best=0;flyoutMerge=true;
                const auto at=QPointF(global)-area.topLeft();QVariant insertion;
                QMetaObject::invokeMethod(item,"mergeBeforePanelAt",Q_RETURN_ARG(QVariant,insertion),Q_ARG(QVariant,at.x()),Q_ARG(QVariant,at.y()));
                beforePanel=insertion.toString();
            }
            return;
        }
        const auto offer=[&](qreal distance,const QString &edge,QPointF contact) {
            contact.setX(std::clamp(contact.x(),area.left()+1,area.right()-1));
            contact.setY(std::clamp(contact.y(),area.top()+1,area.bottom()-1));
            if(distance<=24 && distance<best && exposed(item->window(),contact,workspace)) {
                best=distance;flyoutMerge=false;beforePanel.clear();target=workspace?"__workspace_"+edge:id;placement=workspace?edge:wholeColumn?"column-"+edge:sidePlacement(id,edge);
                preview=placement.startsWith("column-")?columnRect(id):area;
            }
        };
        const auto at=QPointF(global)-area.topLeft();
        if(area.adjusted(-24,-24,24,24).contains(global)) {
            if(global.y()>=area.top() && global.y()<=area.bottom()) {
                offer(std::abs(at.x()),"left",{area.left(),qreal(global.y())});
                offer(std::abs(at.x()-area.width()),"right",{area.right(),qreal(global.y())});
            }
            if(!workspace && !wholeColumn && global.x()>=area.left() && global.x()<=area.right()) {
                // Tabs remain a deliberate merge target; the panel body never is.
                if(!m_dragGroups.contains("__toolstrip") && at.y()>=8 && at.y()<28 && at.x()>24 && at.x()<area.width()-24)offer(0,"merge",global);
                else offer(std::abs(at.y()),"before",{qreal(global.x()),area.top()});
                offer(std::abs(at.y()-area.height()),"after",{qreal(global.x()),area.bottom()});
            }
        }

    };
    if(!suppressed) {
        // Expanded collapsed categories are independent merge targets. Keep their
        // presentation separate from the rail geometry used by column docking.
        for(auto it=m_flyoutTargets.cbegin();it!=m_flyoutTargets.cend();++it)
            if(index(it.key())>=0 && !m_dragGroups.contains(it.key()) && hostFor(it.key())!=m_dragHost)consider(it.key(),it.value(),false,{},true);
        // Main outer edges win ties, but covered edges do not steal another host.
        consider({},m_workspaceArea,true);
        for(auto it=m_targets.cbegin();it!=m_targets.cend();++it)
            if(!m_dragGroups.contains(it.key()) && hostFor(it.key())!=m_dragHost)consider(it.key(),it.value(),false);
        QSet<QString> columns;
        for(auto it=m_targets.cbegin();it!=m_targets.cend();++it) {
            if(index(it.key())<0 || m_dragGroups.contains(it.key()) || hostFor(it.key())==m_dragHost)continue;
            const auto first=columnGroups(it.key()).first();
            if(columns.contains(first))continue;
            columns.insert(first);consider(first,it.value(),false,columnRect(it.key()));
        }
    }
    m_dockingSuppressed=suppressed;m_dragTarget=target;m_dragPlacement=placement;m_dragBeforePanel=beforePanel;m_dragFlyoutMerge=flyoutMerge;m_dragPreviewRect=preview;emit dragModifiersChanged();
}
void WorkspaceManager::resetLayout() {
    m_panelViews.clear();
    m_toolWidth=36;
    m_iconGroups.clear();
    m_panels.clear();
    const QStringList ids{"color","brush","layers","history","navigator","brush-settings"};
    const QStringList titles{QStringLiteral("颜色"),QStringLiteral("画笔"),QStringLiteral("图层"),QStringLiteral("历史记录"),QStringLiteral("导航"),QStringLiteral("画笔设置")};
    for (int i=0; i<ids.size(); ++i) m_panels.insert(ids[i], {{"title",titles[i]},{"kind",ids[i]}});
    m_groups = {{newId(),"right",{"color"},"color",{100,100,190,300},"right",false,300},
                {newId(),"right",{"layers","history","navigator"},"layers",{160,160,240,400},"right",false,460},
                {newId(),"left",{"brush","brush-settings"},"brush-settings",{100,100,180,420},"left",false,420}};
    m_leftCollapsed=false; m_rightCollapsed=false; m_leftWidth=180; m_rightWidth=190;
    m_uiRevision=2;
    m_toolsFloating=false;emit toolStripChanged();
    initializeDocks();
    emit dockMetricsChanged();
    emit groupsChanged();
}
int WorkspaceManager::index(const QString &id) const { for (int i=0;i<m_groups.size();++i) if(m_groups[i].id==id) return i; return -1; }
QString WorkspaceManager::hostFor(const QString &group) const {
    for(auto it=m_docks.cbegin();it!=m_docks.cend();++it) if(DockTree::leaves(it.value()).contains(group)) return it.key();
    return {};
}
QStringList WorkspaceManager::columnGroups(const QString &group) const {
    QStringList result{group};
    std::function<bool(const DockTree::Node&)> vertical=[&](const auto &node) {
        if(node.isEmpty())return false;
        if(node.contains("group"))return index(node.value("group").toString())>=0;
        return (node.value("axis")=="vertical" || node.value("role")=="row") && vertical(node.value("first").toObject()) && vertical(node.value("second").toObject());
    };
    std::function<void(const DockTree::Node&)> visit=[&](const auto &node) {
        if(node.isEmpty() || !DockTree::leaves(node).contains(group))return;
        if(vertical(node)){result=DockTree::leaves(node);return;}
        if(!node.contains("group")){visit(node.value("first").toObject());visit(node.value("second").toObject());}
    };
    visit(m_docks.value(hostFor(group)));return result;
}
DockTree::Node WorkspaceManager::categoryTree(const QString &group) const {
    DockTree::Node result=DockTree::leaf(group);
    std::function<bool(const DockTree::Node&)> row=[&](const auto &node) {
        if(node.contains("group"))return index(node.value("group").toString())>=0;
        return node.value("role")=="row" && row(node.value("first").toObject()) && row(node.value("second").toObject());
    };
    std::function<void(const DockTree::Node&)> visit=[&](const auto &node) {
        if(node.isEmpty() || !DockTree::leaves(node).contains(group))return;
        if(row(node)){result=node;return;}
        visit(node.value("first").toObject());visit(node.value("second").toObject());
    };
    visit(m_docks.value(hostFor(group)));return result;
}
QStringList WorkspaceManager::categoryGroups(const QString &group) const {return DockTree::leaves(categoryTree(group));}
QString WorkspaceManager::groupForPanel(const QString &panel) const {
    for(const auto &g:m_groups)if(g.location!="hidden" && g.panels.contains(panel))return g.id;
    return {};
}
QVariantMap WorkspaceManager::categoryDefinition(const QString &group) const {
    const auto ids=categoryGroups(group);QStringList panels;
    for(const auto &id:ids)panels.append(groupDefinition(id).value("panels").toStringList());
    return {{"id",ids.first()},{"groups",ids},{"panels",panels},{"minimumWidth",dockMinimum(categoryTree(group),true).width()+2},
            {"minimumHeight",dockMinimum(categoryTree(group),true).height()+30}};
}
QRectF WorkspaceManager::columnRect(const QString &group) const {
    QRectF result;
    const auto column=columnGroups(group);
    for(const auto &id:column) {
        const auto item=m_targets.value(id);
        if(item && item->isVisible())result=result.united(QRectF(item->mapToGlobal({0,0}),QSizeF(item->width(),item->height())));
        if(item && item->parentItem() && isIconGroup(id))
            for(auto *background:item->parentItem()->childItems())
                if(background->isVisible() && background->objectName()=="__railBackground:"+column.first())
                    result=result.united(QRectF(background->mapToGlobal({0,0}),QSizeF(background->width(),background->height())));
    }
    return result;
}
QString WorkspaceManager::sidePlacement(const QString &group,const QString &edge) const {
    if((edge!="left" && edge!="right") || index(group)<0)return edge;
    const auto item=m_targets.value(group);if(!item)return edge;
    const auto area=QRectF(item->mapToGlobal({0,0}),QSizeF(item->width(),item->height()));
    const auto column=columnRect(group);
    const bool outer=edge=="left"?std::abs(area.left()-column.left())<2:std::abs(area.right()-column.right())<2;
    return outer?"column-"+edge:edge;
}
void WorkspaceManager::setColumnCollapsed(const QString &group,bool collapsed) {
    const auto host=hostFor(group);const auto ids=columnGroups(group);
    if(std::all_of(ids.cbegin(),ids.cend(),[&](const auto &id){return index(id)<0 || isIconGroup(id)==collapsed;}))return;
    retainDockSizes(host);
    for(const auto &id:ids)if(index(id)>=0){if(collapsed)m_iconGroups.insert(id);else m_iconGroups.remove(id);}
    const auto location=groupDefinition(group).value("location").toString();
    if(!collapsed){if(location=="left")m_leftCollapsed=false;if(location=="right")m_rightCollapsed=false;}
    fitFloatingDockWidth(host);
    emit dockMetricsChanged();emit groupsChanged();
}
void WorkspaceManager::retainDockSizes(const QString &host) {
    if(host.isEmpty())return;
    const auto size=host=="main" && m_workspaceArea?QSize(qRound(m_workspaceArea->width()),qRound(m_workspaceArea->height())):m_windowGeometry.value(host).size()-QSize(2,2);
    for(const auto &value:layoutItems(host,size.width(),size.height())) {
        const auto data=value.toMap();const auto id=data.value("id").toString();
        if(data.value("kind")!="leaf" || index(id)<0 || isIconGroup(id))continue;
        const auto rect=data.value("rect").toRectF();
        if(rect.width()>0)m_retainedWidths.insert(id,rect.width());
        if(rect.height()>0)m_retainedHeights.insert(id,rect.height());
    }
}
qreal WorkspaceManager::retainedDockWidth(const DockTree::Node &node) const {
    if(node.isEmpty())return -1;
    if(node.contains("group")) {
        const auto id=node.value("group").toString();
        if(id=="__toolstrip")return m_toolWidth;
        if(isIconGroup(id))return 28;
        return m_retainedWidths.value(id,-1);
    }
    const auto ids=DockTree::leaves(node);
    if(node.value("role")=="row" && std::all_of(ids.cbegin(),ids.cend(),[this](const auto &id){return isIconGroup(id);}))return 28;
    const auto a=retainedDockWidth(node.value("first").toObject()),b=retainedDockWidth(node.value("second").toObject());
    if(a<0 || b<0)return -1;
    return node.value("axis")=="horizontal"?a+b+1:std::max(a,b);
}
void WorkspaceManager::fitFloatingDockWidth(const QString &host) {
    if(host=="main" || !m_windowGeometry.contains(host))return;
    const auto width=retainedDockWidth(m_docks.value(host));
    if(width>0)m_windowGeometry[host].setWidth(std::clamp(qRound(width)+2,36,3000));
}
void WorkspaceManager::registerTarget(const QString &group,QQuickItem *item){if(group!="__canvas")m_targets[group]=item;}
void WorkspaceManager::registerFlyoutTarget(const QString &group,QQuickItem *item){if(index(group)>=0 && item)m_flyoutTargets[group]=item;}
void WorkspaceManager::unregisterFlyoutTarget(const QString &group,QQuickItem *item){if(m_flyoutTargets.value(group)==item)m_flyoutTargets.remove(group);}
void WorkspaceManager::registerWorkspace(QQuickItem *item){
    if(m_workspaceArea==item)return;m_workspaceArea=item;if(!item)return;
    connect(item,&QQuickItem::widthChanged,this,[this,item]{if(m_workspaceArea==item)for(const auto &id:DockTree::leaves(m_docks.value("main")))if(!isIconGroup(id))m_retainedWidths.remove(id);});
    connect(item,&QQuickItem::heightChanged,this,[this,item]{if(m_workspaceArea==item)for(const auto &id:DockTree::leaves(m_docks.value("main")))m_retainedHeights.remove(id);});
}
void WorkspaceManager::initializeDocks() {
    m_retainedHeights.clear();
    m_retainedWidths.clear();
    m_docks.clear(); m_windowGeometry.clear();
    DockTree::Node left,right;
    int leftHeight=0,rightHeight=0;
    for(const auto &g:m_groups) {
        if(g.location=="floating") { m_docks.insert(g.id,DockTree::leaf(g.id)); m_windowGeometry.insert(g.id,g.geometry); }
        else if(g.location=="left") { left=DockTree::split(left,DockTree::leaf(g.id),"vertical",leftHeight?double(leftHeight)/(leftHeight+g.dockHeight):.5);leftHeight+=g.dockHeight; }
        else if(g.location=="right") { right=DockTree::split(right,DockTree::leaf(g.id),"vertical",rightHeight?double(rightHeight)/(rightHeight+g.dockHeight):.5);rightHeight+=g.dockHeight; }
    }
    auto main=DockTree::split(DockTree::leaf("__canvas"),right,"horizontal",.8,"right");
    main=DockTree::split(left,main,"horizontal",.15,"left");
    if(m_toolsFloating) { m_docks.insert("__toolstrip",DockTree::leaf("__toolstrip"));m_windowGeometry.insert("__toolstrip",QRect(m_toolPosition,QSize(m_toolWidth+2,382))); }
    else main=DockTree::split(DockTree::leaf("__toolstrip"),main,"horizontal",.05,"toolsFirst");
    m_docks.insert("main",main);
}
void WorkspaceManager::removeDock(const QString &group) {
    const auto host=hostFor(group); if(host.isEmpty()) return;
    const auto column=columnGroups(group);
    if(index(group)>=0)for(const auto &id:column) {
        if(id==group || index(id)<0 || isIconGroup(id))continue;
        const auto item=m_targets.value(id);
        if(item && item->height()>0)m_retainedHeights.insert(id,item->height());
    }
    m_retainedHeights.remove(group);
    m_retainedWidths.remove(group);
    const auto geometry=m_windowGeometry.value(host);
    const auto previous=host=="main"?QVariantList{}:layoutItems(host,geometry.width()-2,geometry.height()-2);
    auto &tree=m_docks[host]; DockTree::remove(tree,group);
    if(host!="main" && !tree.isEmpty()) {
        QRectF remaining;
        for(const auto &entry:previous) {
            const auto item=entry.toMap();
            if(item.value("kind")=="leaf" && item.value("id")!=group)
                remaining=remaining.united(item.value("rect").toRectF());
        }
        if(!remaining.isEmpty())m_windowGeometry[host]=QRect(geometry.topLeft()+remaining.topLeft().toPoint(),remaining.size().toSize()+QSize(2,2));
    }
    if(DockTree::leaves(tree)==QStringList{"__toolstrip"} && host!="main")m_windowGeometry[host].setWidth(m_toolWidth+2);
    if(tree.isEmpty() && host!="main") { m_docks.remove(host); m_windowGeometry.remove(host); }
}
bool WorkspaceManager::dockColumn(const QString &host,const QString &location,const QString &target,const QString &edge) {
    const auto ids=DockTree::leaves(m_docks.value(host));
    if(host=="main" || ids.isEmpty() || !std::all_of(ids.cbegin(),ids.cend(),[this](const auto &id){return index(id)>=0;}))return false;
    const auto targetHost=target.isEmpty()?QStringLiteral("main"):hostFor(target);
    if(targetHost.isEmpty() || targetHost==host)return false;
    auto destination=m_docks.value(targetHost);const auto tree=m_docks.value(host);
    if(target.isEmpty())destination=DockTree::split(location=="left"?tree:destination,location=="left"?destination:tree,"horizontal",location=="left"?.25:.75);
    else if(!DockTree::insertBlock(destination,columnGroups(target),tree,edge.mid(7)))return false;
    m_docks.remove(host);m_windowGeometry.remove(host);m_docks[targetHost]=destination;
    if(location=="left" || location=="right") {
        auto &legacy=location=="left"?m_leftCollapsed:m_rightCollapsed;
        if(legacy){for(const auto &g:m_groups)if(g.location==location)m_iconGroups.insert(g.id);legacy=false;}
    }
    for(const auto &id:ids){auto &g=m_groups[index(id)];g.location=location;if(location=="left" || location=="right")g.home=location;}
    if(targetHost!="main"){auto geometry=m_windowGeometry.value(targetHost);geometry.setSize(geometry.size().expandedTo(dockMinimum(destination).toSize()+QSize(4,4)));m_windowGeometry[targetHost]=safeGeometry(geometry);}
    syncToolsLocation();emit groupsChanged();return true;
}
void WorkspaceManager::addDock(const QString &group,const QString &location,const QString &target,const QString &edge,bool independentColumn) {
    if(!target.isEmpty()) {
        const auto host=hostFor(target);
        const bool column=edge.startsWith("column-");
        const auto mode=column?edge.mid(7):edge;
        const bool row=(mode=="left" || mode=="right") && !column && group!="__toolstrip" && target!="__toolstrip";
        const auto targets=column || group=="__toolstrip"?columnGroups(target):categoryGroups(target);
        const bool inserted=!host.isEmpty() && (target=="__toolstrip"?
            DockTree::insert(m_docks[host],target,group,mode):DockTree::insertAround(m_docks[host],targets,group,mode,row));
        if(inserted) {
            if(host!="main") {
                auto geometry=m_windowGeometry.value(host);const auto minimum=dockMinimum(m_docks[host]).toSize()+QSize(4,4);
                geometry.setSize(geometry.size().expandedTo(minimum));m_windowGeometry[host]=safeGeometry(geometry);
            }
            return;
        }
    }
    if(location=="floating") {
        const int at=index(group);
        const auto size=at>=0?m_groups[at].geometry.size():group=="__canvas"?QSize(900,650):QSize(m_toolWidth+2,382);
        auto geometry=safeGeometry(QRect(QCursor::pos()-QPoint(24,12),size));
        if(group=="__toolstrip") geometry=QRect(m_toolPosition,QSize(m_toolWidth+2,382));
        const auto host=m_docks.contains(group)?newId():group;
        m_docks.insert(host,DockTree::leaf(group));m_windowGeometry.insert(host,geometry);
        if(at>=0) m_groups[at].geometry=geometry;
        return;
    }
    if(independentColumn) {
        const bool before=location=="left";
        auto &main=m_docks["main"];
        main=DockTree::split(before?DockTree::leaf(group):main,before?main:DockTree::leaf(group),"horizontal",before?.25:.75);
        return;
    }
    const auto mainLeaves=DockTree::leaves(m_docks.value("main"));
    QString beside;
    for(const auto &id:mainLeaves) { const int at=index(id); if(at>=0 && m_groups[at].location==location) beside=id; }
    if(group!="__toolstrip" && !beside.isEmpty()) { DockTree::insert(m_docks["main"],beside,group,"after"); return; }
    if(mainLeaves.contains("__canvas") && group!="__toolstrip") {
        DockTree::insert(m_docks["main"],"__canvas",group,location=="left"?"left":"right");return;
    }
    const bool before=location=="left" || (group=="__toolstrip" && location!="right");
    auto &main=m_docks["main"];
    main=DockTree::split(before?DockTree::leaf(group):main,before?main:DockTree::leaf(group),"horizontal",before?.25:.75,
                         group=="__toolstrip"?(before?"toolsFirst":"toolsSecond"):QString());
}
void WorkspaceManager::syncToolsLocation() {
    const auto host=hostFor("__toolstrip"); const bool floating=host!="main";
    if(floating) m_toolPosition=m_windowGeometry.value(host,QRect(m_toolPosition,QSize(m_toolWidth+2,382))).topLeft();
    m_toolsFloating=floating; emit toolStripChanged();
}
QVariantList WorkspaceManager::floatingWindows() const {
    QVariantList result;
    for(auto it=m_docks.cbegin();it!=m_docks.cend();++it) {
        if(it.key()=="main") continue;
        const auto ids=DockTree::leaves(it.value()); if(ids.isEmpty()) continue;
        auto geometry=m_windowGeometry.value(it.key(),QRect(100,100,320,440));
        if(ids==QStringList{"__toolstrip"})geometry.setWidth(m_toolWidth+2);
        const auto minimum=dockMinimum(it.value());
        QStringList panels;
        for(const auto &id:ids) panels.append(groupDefinition(id).value("panels").toStringList());
        const bool collapsed=std::all_of(ids.cbegin(),ids.cend(),[this](const auto &id){return isIconGroup(id);});
        const bool icons=std::all_of(ids.cbegin(),ids.cend(),[this](const auto &id){return m_iconGroups.contains(id);});
        result.append(QVariantMap{{"id",it.key()},{"groups",ids},{"panels",panels},{"single",ids.size()==1},{"icons",icons},
            {"collapsed",collapsed},{"compactHeight",minimum.height()+2},
            {"x",geometry.x()},{"y",geometry.y()},{"width",geometry.width()},{"height",geometry.height()},
            {"minimumWidth",minimum.width()+2},{"minimumHeight",minimum.height()+2}});
    }
    return result;
}
QSizeF WorkspaceManager::dockMinimum(const DockTree::Node &node,bool expanded) const {
    if(node.isEmpty()) return {};
    if(node.contains("group")) {
        const auto id=node.value("group").toString();
        if(id=="__canvas") return {320,200};
        if(id=="__toolstrip") return {qreal(m_toolWidth),380};
        const int at=index(id);if(at<0)return {};
        const auto &g=m_groups[at];
        const bool first=columnGroups(id).first()==id;
        if(!expanded && isIconGroup(id)) return {28,qreal((first?12:0)+28*g.panels.size())};
        const auto kind=panelDefinition(g.active).value("kind").toString();
        return {g.location=="right"?190.:150.,kind=="layers"?250.:kind=="brush-settings"?260.:120.};
    }
    const auto ids=DockTree::leaves(node);
    if(!expanded && node.value("role")=="row" && std::all_of(ids.cbegin(),ids.cend(),[this](const auto &id){return isIconGroup(id);})) {
        int count=0;for(const auto &id:ids)count+=m_groups[index(id)].panels.size();
        return {28,qreal((columnGroups(ids.first()).first()==ids.first()?12:0)+28*count)};
    }
    const auto first=dockMinimum(node.value("first").toObject(),expanded),second=dockMinimum(node.value("second").toObject(),expanded);
    if(node.value("axis")=="horizontal")return {first.width()+second.width()+1,std::max(first.height(),second.height())};
    const bool icons=!expanded && std::all_of(ids.cbegin(),ids.cend(),[this](const auto &id){return isIconGroup(id);});
    return {std::max(first.width(),second.width()),first.height()+second.height()+(icons?8:1)};
}
QVariantList WorkspaceManager::layoutItems(const QString &host,int width,int height) const {
    QVariantList result;
    const bool expanded=host.startsWith("__category:");
    const auto tree=expanded?categoryTree(host.mid(11)):m_docks.value(host);
    const bool keepWidths=!expanded;
    const auto rail=[&](const QString &id) {return !expanded && isIconGroup(id);};
    std::function<qreal(const DockTree::Node&)> retainedHeight=[&](const auto &node)->qreal {
        if(expanded || node.isEmpty())return -1;
        if(node.contains("group")) {
            const auto id=node.value("group").toString();
            if(rail(id))return dockMinimum(node).height();
            return m_retainedHeights.value(id,-1);
        }
        const auto a=retainedHeight(node.value("first").toObject()),b=retainedHeight(node.value("second").toObject());
        if(a<0 || b<0)return -1;
        return node.value("axis")=="horizontal"?std::max(a,b):a+b+1;
    };
    std::function<bool(const DockTree::Node&,bool)> compact=[&](const auto &node,bool) {
        const auto ids=DockTree::leaves(node);
        return !ids.isEmpty() && std::all_of(ids.cbegin(),ids.cend(),[&](const auto &id){return rail(id);});
    };
    std::function<void(const DockTree::Node&,QRectF,bool)> visit=[&](const auto &node,QRectF rect,bool inRail) {
        if(node.isEmpty()) return;
        const bool allRail=compact(node,false);
        const auto savedHeight=retainedHeight(node);
        if(savedHeight>0 && !allRail && rect.height()>savedHeight) {
            result.append(QVariantMap{{"id","__panelBackground:"+DockTree::leaves(node).first()},{"kind","railBackground"},{"rect",rect}});
            rect.setHeight(savedHeight);
        }
        if(allRail && !inRail)result.append(QVariantMap{{"id","__railBackground:"+DockTree::leaves(node).first()},{"kind","railBackground"},{"rect",rect}});
        if(allRail && node.value("role")=="row") {
            const auto ids=DockTree::leaves(node);auto data=groupDefinition(ids.first());QStringList panels;
            for(const auto &id:ids)panels.append(groupDefinition(id).value("panels").toStringList());
            data.insert("panels",panels);data.insert("kind","leaf");data.insert("rail",true);data.insert("columnFirst",columnGroups(ids.first()).first()==ids.first());
            rect.setHeight(std::min(rect.height(),dockMinimum(node).height()));data.insert("rect",rect);result.append(data);return;
        }
        if(node.contains("group")) {
            auto data=groupDefinition(node.value("group").toString()); data.insert("kind","leaf");data.insert("rail",rail(data.value("id").toString()));
            const auto id=data.value("id").toString();data.insert("columnFirst",expanded || categoryGroups(id).contains(columnGroups(id).first()));
            if(compact(node,false))rect.setHeight(std::min(rect.height(),dockMinimum(node).height()));
            data.insert("rect",rect); result.append(data); return;
        }
        const bool horizontal=node.value("axis")=="horizontal";
        const auto first=node.value("first").toObject(),second=node.value("second").toObject();
        const auto amin=dockMinimum(first,expanded),bmin=dockMinimum(second,expanded);
        const bool separator=!horizontal && allRail;const qreal gap=separator?8:1;
        if(!horizontal && allRail)rect.setHeight(std::min(rect.height(),amin.height()+bmin.height()+gap));
        const qreal space=std::max(qreal(0),(horizontal?rect.width():rect.height())-gap);
        qreal a=space*node.value("ratio").toDouble(.5);
        if(!horizontal) {
            const auto ah=retainedHeight(first),bh=retainedHeight(second);
            if(ah>0)a=ah;
            else if(bh>0)a=space-bh;
        }
        const auto preferred=node.value("preferred").toString();
        if(horizontal && preferred=="left") a=m_leftCollapsed?28:m_leftWidth;
        if(horizontal && preferred=="right") a=space-(m_rightCollapsed?28:m_rightWidth);
        const qreal low=horizontal?amin.width():amin.height(),high=horizontal?bmin.width():bmin.height();
        if(compact(first,horizontal)) a=low;
        else if(compact(second,horizontal)) a=space-high;
        if(horizontal && keepWidths) {
            const auto aw=retainedDockWidth(first),bw=retainedDockWidth(second);
            if(aw>0)a=aw;else if(bw>0)a=space-bw;
        }
        // The toolbar is fixed-width even when its neighbour becomes an icon rail.
        if(horizontal && (preferred=="toolsFirst" || first.value("group")=="__toolstrip"))a=m_toolWidth;
        if(horizontal && (preferred=="toolsSecond" || second.value("group")=="__toolstrip"))a=space-m_toolWidth;
        if(space>=low+high) a=std::clamp(a,low,space-high);
        else a=low+high>0?space*low/(low+high):space/2;
        auto ar=rect,br=rect,handle=rect;
        if(horizontal) {ar.setWidth(a);handle.setX(rect.x()+a);handle.setWidth(1);br.setX(rect.x()+a+1);br.setWidth(std::max(qreal(0),space-a));}
        else {ar.setHeight(a);handle.setY(rect.y()+a);handle.setHeight(gap);br.setY(rect.y()+a+gap);br.setHeight(std::max(qreal(0),space-a));}
        result.append(QVariantMap{{"id",node.value("id").toString()},{"kind",separator?"railSeparator":"split"},{"axis",horizontal?"horizontal":"vertical"},{"rect",handle},{"area",rect},{"toolsSide",horizontal && first.value("group")=="__toolstrip"?"first":horizontal && second.value("group")=="__toolstrip"?"second":""}});
        visit(first,ar,inRail || allRail);visit(second,br,inRail || allRail);
    };
    visit(tree,QRectF(0,0,std::max(0,width),std::max(0,height)),false);return result;
}
void WorkspaceManager::setToolStripWidth(int width) {
    const int next=std::clamp(width,36,72);if(next==m_toolWidth)return;
    m_toolWidth=next;
    const auto host=hostFor("__toolstrip");const auto ids=DockTree::leaves(m_docks.value(host));
    const bool folded=host!="main" && std::any_of(ids.cbegin(),ids.cend(),[this](const auto &id){return isIconGroup(id);});
    if(folded)fitFloatingDockWidth(host);
    emit toolStripChanged();emit layoutChanged();if(folded)emit groupsChanged();
}
void WorkspaceManager::setSplitRatio(const QString &host,const QString &split,double ratio) {
    if(!std::isfinite(ratio) || !m_docks.contains(host)) return;
    if(DockTree::setRatio(m_docks[host],split,ratio)) {
        std::function<void(const DockTree::Node&)> resetLengths=[&](const auto &node) {
            if(node.value("id")==split) {
                for(const auto &id:DockTree::leaves(node)) {
                    if(node.value("axis")=="vertical")m_retainedHeights.remove(id);
                    else if(!isIconGroup(id))m_retainedWidths.remove(id);
                }
                return;
            }
            if(!node.contains("group")){resetLengths(node.value("first").toObject());resetLengths(node.value("second").toObject());}
        };
        resetLengths(m_docks[host]);
        emit layoutChanged();
    }
}
QVariantMap WorkspaceManager::groupDefinition(const QString &id) const {
    if(id=="__canvas" || id=="__toolstrip") {
        const auto host=hostFor(id); const auto geometry=m_windowGeometry.value(host,id=="__canvas"?QRect(100,100,900,650):QRect(100,100,38,382));
        return {{"id",id},{"host",host},{"location",host=="main"?"center":"floating"},{"panels",QStringList{id}},{"active",id},
                {"x",geometry.x()},{"y",geometry.y()},{"width",geometry.width()},{"height",geometry.height()},{"collapsed",false}};
    }
    const int i=index(id); if(i<0) return {};
    const auto &g=m_groups[i];
    return {{"id",g.id},{"host",hostFor(id)},{"location",g.location},{"panels",g.panels},{"active",g.active},
            {"x",g.geometry.x()},{"y",g.geometry.y()},{"width",g.geometry.width()},{"height",g.geometry.height()},
            {"collapsed",false},{"icons",isIconGroup(g.id)},{"dockHeight",g.dockHeight}};
}
QVariantList WorkspaceManager::groupsAt(const QString &location) const {
    QVariantList result;
    for(const auto &g:m_groups) if(g.location==location) result.append(groupDefinition(g.id));
    return result;
}
QStringList WorkspaceManager::visiblePanels() const {
    QStringList result;
    for(const auto &g:m_groups) if(g.location!="hidden") result.append(g.panels);
    return result;
}
QStringList WorkspaceManager::allPanels() const {
    QStringList result{"brush","color","layers","history","navigator"};
    auto custom=m_panels.keys(); custom.sort();
    for(const auto &id:custom) if(!result.contains(id)) result.append(id);
    return result;
}
void WorkspaceManager::setLeftCollapsed(bool value) { if(m_leftCollapsed==value) return; m_leftCollapsed=value; emit dockMetricsChanged(); }
void WorkspaceManager::setRightCollapsed(bool value) { if(m_rightCollapsed==value) return; m_rightCollapsed=value; emit dockMetricsChanged(); }
void WorkspaceManager::setLeftDockWidth(int value) { value=std::clamp(value,150,520); if(value==m_leftWidth)return; m_leftWidth=value;for(const auto &g:m_groups)if(g.location=="left")m_retainedWidths.remove(g.id);emit dockMetricsChanged(); }
void WorkspaceManager::setRightDockWidth(int value) { value=std::clamp(value,190,520); if(value==m_rightWidth)return; m_rightWidth=value;for(const auto &g:m_groups)if(g.location=="right")m_retainedWidths.remove(g.id);emit dockMetricsChanged(); }
void WorkspaceManager::setPanelOption(const QString &key,bool enabled) {
    if(key.isEmpty() || (m_panelOptions.contains(key) && m_panelOptions.value(key).toBool()==enabled))return;
    m_panelOptions.insert(key,enabled);
    if(m_settingsFile.isEmpty())
        QSettings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse").setValue("panelOptions",m_panelOptions);
    else
        QSettings(m_settingsFile,QSettings::IniFormat).setValue("panelOptions",m_panelOptions);
    emit panelOptionsChanged();
}
QVariantMap WorkspaceManager::panelDefinition(const QString &id) const {
    if(id=="__canvas") return {{"title",QStringLiteral("画布")},{"kind","canvas"}};
    if(id=="__toolstrip") return {{"title",QStringLiteral("工具条")},{"kind","tools"}};
    return m_panels.value(id);
}
void WorkspaceManager::setActive(const QString &group,const QString &panel) {
    const int i=index(group); if(i<0 || !m_groups[i].panels.contains(panel) || m_groups[i].active==panel) return;
    m_groups[i].active=panel; emit groupStateChanged(group);
    // Selection and collapse never destroy floating windows or active controls.
}
void WorkspaceManager::swapPanelTabs(const QString &group,const QString &first,const QString &second) {
    const int at=index(group);if(at<0 || first==second)return;
    auto &panels=m_groups[at].panels;const auto a=panels.indexOf(first),b=panels.indexOf(second);
    if(a<0 || b<0)return;
    panels.swapItemsAt(a,b);emit groupsChanged();
}
void WorkspaceManager::updateDockHeight(const QString &group,int height) {
    const int i=index(group); if(i>=0 && !m_groups[i].collapsed && m_groups[i].location!="floating" && height>80)
        m_groups[i].dockHeight=std::clamp(height,100,2000);
}
QString WorkspaceManager::payload(const QString &group,const QString &panel,bool whole) const {
    return QString::fromUtf8(QJsonDocument(QJsonObject{{"group",group},{"panel",panel},{"whole",whole}}).toJson(QJsonDocument::Compact));
}
bool WorkspaceManager::dockPayload(const QString &data,const QString &location,const QString &target,
                                   const QString &placement,const QString &beforePanel) {
    if(data.size()>1024 || !QStringList{"left","right","floating","center","main"}.contains(location) ||
       !QStringList{"merge","before","after","left","right","top","bottom","column-left","column-right"}.contains(placement)) return false;
    const auto object=QJsonDocument::fromJson(data.toUtf8()).object();
    const QString source=object.value("group").toString(), panel=object.value("panel").toString();
    if(source=="__canvas" || target=="__canvas")return false;
    int from=index(source), to=index(target);
    const bool special=source=="__canvas" || source=="__toolstrip";
    const bool targetSpecial=target=="__canvas" || target=="__toolstrip";
    if((from<0 && !special) || (!target.isEmpty() && ((!targetSpecial && to<0) || groupDefinition(target).value("location").toString()!=location))) return false;
    if(!target.isEmpty() && hostFor(target).isEmpty()) return false;
    if(special) {
        if(source==target || !beforePanel.isEmpty() || hostFor(source).isEmpty() || !object.value("whole").toBool() || !object.value("panel").toString().isEmpty()) return false;
        removeDock(source);
        addDock(source,location,target,placement=="merge"?"right":placement);
        syncToolsLocation(); emit groupsChanged(); return true;
    }
    const QString mode=targetSpecial && placement=="merge"?QStringLiteral("right"):placement;
    const auto original=m_groups[from];
    const bool whole=object.value("whole").toBool(false);
    const bool originalIcons=isIconGroup(source);
    const bool returningColumn=whole && original.location=="floating" && (location=="left" || location=="right") && (target.isEmpty() || mode.startsWith("column-"));
    const bool targetIcons=!returningColumn && (isIconGroup(target) || (target.isEmpty() && location!="floating" && std::any_of(m_groups.cbegin(),m_groups.cend(),[&](const auto &g){return g.location==location && isIconGroup(g.id);})));
    if(!whole && !original.panels.contains(panel)) return false;
    if(!beforePanel.isEmpty() && (to<0 || mode!="merge" || !m_groups[to].panels.contains(beforePanel))) return false;
    const QStringList moving=whole?original.panels:QStringList{panel};
    if(source==target) {
        if(whole) return false;
        if(mode=="merge") {
            auto &g=m_groups[from];
            if(beforePanel==panel) return true;
            g.panels.removeAll(panel);
            const int at=beforePanel.isEmpty()?g.panels.size():g.panels.indexOf(beforePanel);
            g.panels.insert(at,panel); g.active=panel;
            emit groupsChanged(); return true;
        }
        if(original.panels.size()==1) return false;
    }
    // Whole groups retain identity, collapse state and preferred size when moved.
    if(whole && (to<0 || mode!="merge")) {
        if(returningColumn) {
            auto &legacy=location=="left"?m_leftCollapsed:m_rightCollapsed;
            if(legacy){for(const auto &g:m_groups)if(g.location==location)m_iconGroups.insert(g.id);legacy=false;}
        }
        removeDock(source);
        auto g=m_groups.takeAt(from);
        g.location=location;
        if(location=="left" || location=="right") g.home=location;
        else g.geometry=safeGeometry(QRect(QCursor::pos()-QPoint(30,10),g.geometry.size()));
        to=index(target);
        const int at=to<0?m_groups.size():to+(mode=="after" || mode=="bottom" || mode=="right"?1:0);
        m_groups.insert(at,g);
        if((originalIcons && (returningColumn || target.isEmpty())) || targetIcons)m_iconGroups.insert(g.id);
        else m_iconGroups.remove(g.id);
        addDock(g.id,location,target,mode,returningColumn && target.isEmpty());
    } else {
        for(const auto &id:moving) m_groups[from].panels.removeAll(id);
        if(m_groups[from].panels.isEmpty()) { removeDock(source);m_iconGroups.remove(source);m_groups.removeAt(from); }
        else if(!m_groups[from].panels.contains(m_groups[from].active)) m_groups[from].active=m_groups[from].panels.first();
        to=index(target);
        if(to>=0 && mode=="merge") {
            auto &g=m_groups[to];
            int at=beforePanel.isEmpty()?g.panels.size():g.panels.indexOf(beforePanel);
            for(const auto &id:moving) g.panels.insert(at++,id);
            g.active=moving.first(); g.collapsed=false;
        } else {
            QRect geometry=original.geometry;
            if(location=="floating") geometry=safeGeometry(QRect(QCursor::pos()-QPoint(30,10),geometry.size()));
            Group g{newId(),location,moving,moving.first(),geometry,
                    location=="left" || location=="right"?location:original.home,false,original.dockHeight};
            const int at=to<0?m_groups.size():to+(mode=="after" || mode=="bottom" || mode=="right"?1:0);
            m_groups.insert(at,g);
            if(targetIcons)m_iconGroups.insert(g.id);
            addDock(g.id,location,target,mode);
        }
    }
    syncToolsLocation();emit groupsChanged(); return true;
}
void WorkspaceManager::hidePanel(const QString &group,const QString &panel) {
    const int i=index(group); if(i<0 || m_groups[i].location=="hidden") return;
    if(panel.isEmpty() || m_groups[i].panels.size()==1) {
        if(!panel.isEmpty() && !m_groups[i].panels.contains(panel)) return;
        removeDock(group);
        m_groups[i].location="hidden";
    } else {
        if(!m_groups[i].panels.contains(panel)) return;
        auto g=m_groups[i];
        m_groups[i].panels.removeAll(panel);
        if(m_groups[i].active==panel) m_groups[i].active=m_groups[i].panels.first();
        g.id=newId(); g.location="hidden"; g.panels={panel}; g.active=panel;
        m_groups.append(g);
    }
    emit groupsChanged();
}
void WorkspaceManager::showPanel(const QString &panel) {
    for(const auto &g:m_groups) if(g.panels.contains(panel)) {
        if(g.location!="hidden") { setActive(g.id,panel);
            return; }
        const auto home=g.home;
        QString target;
        for(const auto &candidate:m_groups) if(candidate.location==home){target=candidate.id;break;}
        dockPayload(payload(g.id,panel,false),home,target); return;
    }
}
void WorkspaceManager::beginDrag(const QString &group,const QString &panel,bool whole) {
    if(m_windowDrag.active() || !m_dragHost.isEmpty() || group=="__canvas" || (index(group)<0 && group!="__toolstrip"))return;
    m_beforeDocks=m_docks;m_beforeWindows=m_windowGeometry;m_beforeGroups=m_groups;m_beforeIcons=m_iconGroups;
    m_beforeRetainedHeights=m_retainedHeights;
    m_beforeRetainedWidths=m_retainedWidths;
    const auto oldHost=hostFor(group);const auto cursor=QCursor::pos();
    QString host=oldHost;
    const bool one=DockTree::leaves(m_docks.value(oldHost)).size()==1;
    if(oldHost=="main" || (!whole && (!one || isIconGroup(group) || (index(group)>=0 && m_groups[index(group)].panels.size()>1)))) {
        if(whole && group!="__toolstrip") {
            const auto column=columnGroups(group);DockTree::Node tree;
            std::function<void(const DockTree::Node&)> find=[&](const auto &node){if(node.isEmpty() || !tree.isEmpty())return;if(DockTree::leaves(node)==column){tree=node;return;}if(!node.contains("group")){find(node.value("first").toObject());find(node.value("second").toObject());}};
            find(m_docks.value(oldHost));if(tree.isEmpty())return;
            const auto bounds=columnRect(group);for(const auto &id:column){if(isIconGroup(id))m_iconGroups.insert(id);removeDock(id);}
            host=column.first();if(m_docks.contains(host))host=newId();m_docks[host]=tree;
            auto size=m_groups[index(column.first())].geometry.size();
            if(!bounds.isEmpty())size=QSize(qRound(bounds.width()),qRound(bounds.height()));
            size=size.expandedTo(dockMinimum(tree,true).toSize()+QSize(4,4));
            m_windowGeometry[host]=safeGeometry(QRect(cursor-QPoint(24,4),size));
            for(const auto &id:column)m_groups[index(id)].location="floating";
            syncToolsLocation();emit groupsChanged();
        } else {
            if(!dockPayload(payload(group,panel,whole),"floating"))return;
            if(whole)host=hostFor(group);
            else for(const auto &g:m_groups)if(g.location=="floating" && g.panels.contains(panel)){host=hostFor(g.id);break;}
        }
    }
    m_dragHost=host;m_dragGroups=DockTree::leaves(m_docks.value(host));
    QTimer::singleShot(0,this,[this,host,cursor,oldHost] {
        for(auto *window:QGuiApplication::allWindows())if(window->objectName()=="floatingDock:"+host ||
            (m_dragGroups==QStringList{"__toolstrip"} && window->objectName()=="floatingToolStrip")) {
            const auto offset=host==oldHost?cursor-m_beforeWindows.value(host).topLeft():QPoint(24,4);
            m_windowDrag.start(window,cursor,offset,m_pointerButtons.testFlag(Qt::LeftButton));break;
        }
    });
}
void WorkspaceManager::beginToolStripDrag(){beginDrag("__toolstrip",{},true);}
void WorkspaceManager::updateToolStripPosition(int x,int y) {
    QPoint position(x,y);QScreen *screen=QGuiApplication::screenAt(position);if(!screen)screen=QGuiApplication::primaryScreen();
    if(screen){const auto rect=screen->availableGeometry();position.setX(std::clamp(x,rect.left(),std::max(rect.left(),rect.right()-37)));position.setY(std::clamp(y,rect.top(),std::max(rect.top(),rect.bottom()-381)));}
    if(m_toolPosition==position)return;
    m_toolPosition=position;emit toolStripChanged();
}
void WorkspaceManager::floatToolStrip(int x,int y){updateToolStripPosition(x,y);dockPayload(payload("__toolstrip",{},true),"floating");}
bool WorkspaceManager::dockToolStrip(const QString &data,const QString &location,const QString &target,const QString &placement){
    if(data!="drawverse-tools-v1")return false;
    return dockPayload(payload("__toolstrip",{},true),location,target,placement);
}
bool WorkspaceManager::eventFilter(QObject *watched,QEvent *event) {
    if(rejectTabletInputEvent(event))return true;
    const bool menuMouse=event->type()==QEvent::MouseMove || event->type()==QEvent::MouseButtonPress || event->type()==QEvent::MouseButtonRelease || event->type()==QEvent::MouseButtonDblClick;
    const bool menuTablet=event->type()==QEvent::TabletMove || event->type()==QEvent::TabletPress || event->type()==QEvent::TabletRelease;
    if(!m_menuWindows.isEmpty() && qobject_cast<QWindow*>(watched) && (menuMouse || menuTablet)) {
        const auto *pointer=static_cast<QSinglePointEvent*>(event);
        QWindow *target=nullptr;
        for(auto it=m_menuWindows.crbegin();it!=m_menuWindows.crend();++it)
            if(*it && (*it)->isVisible() && (*it)->geometry().contains(pointer->globalPosition().toPoint())){target=it->data();break;}
        if(target && (menuTablet || target!=watched)) {
            // A popup may be visually above a native panel/canvas while input
            // still names the owner window. Map both mouse and pen to the menu.
            const auto type=menuMouse?event->type():event->type()==QEvent::TabletPress?QEvent::MouseButtonPress:event->type()==QEvent::TabletRelease?QEvent::MouseButtonRelease:QEvent::MouseMove;
            const auto position=target->mapFromGlobal(pointer->globalPosition());
            const auto source=menuTablet?Qt::MouseEventSynthesizedByApplication:static_cast<QMouseEvent*>(event)->source();
            QMouseEvent routed(type,position,position,pointer->globalPosition(),pointer->button(),pointer->buttons(),pointer->modifiers(),source,pointer->pointingDevice());
            routed.setTimestamp(pointer->timestamp());QCoreApplication::sendEvent(target,&routed);
            event->accept();return true;
        }
        if(menuTablet && event->type()==QEvent::TabletPress && !target) {
            const auto windows=m_menuWindows;
            for(const auto &window:windows)if(window && window->isVisible())window->close();
            event->accept();return true;
        }
    }
    if(event->type()==QEvent::MouseButtonPress)m_pointerButtons|=static_cast<QMouseEvent*>(event)->button();
    else if(event->type()==QEvent::MouseButtonRelease)m_pointerButtons&=~Qt::MouseButtons(static_cast<QMouseEvent*>(event)->button());
    if(watched==m_glassWindow && event->type()==QEvent::Hide)m_menuBlur.hide();
    if(event->type()==QEvent::MouseMove && qobject_cast<QWindow*>(watched) && m_menuWindows.contains(qobject_cast<QWindow*>(watched))) {
        // Both native Qt menu popups and fallback hosts grab input for the entire chain.
        // Qt 6.8 forwards only scenePosition to an ancestor, leaving position in child-window
        // coordinates. On the first row that stale y falls inside the menu bar and opens File.
        // Route a fresh event with both coordinates mapped before Qt's popup forwarding runs.
        const auto *move=static_cast<QMouseEvent*>(event);
        QWindow *target=nullptr;
        for(auto it=m_menuWindows.crbegin();it!=m_menuWindows.crend();++it)
            if(*it && (*it)->isVisible() && (*it)->geometry().contains(move->globalPosition().toPoint())){target=it->data();break;}
        if(!target) {
            // The menu owner also exists without the optional Windows blur background.
            for(auto *owner=qobject_cast<QWindow*>(watched);owner && !target;owner=owner->transientParent()) {
                auto *bar=owner->findChild<QQuickItem*>("mainMenuBar");
                if(bar && bar->window()==owner && bar->contains(bar->mapFromGlobal(move->globalPosition())))target=owner;
            }
        }
        if(target && target!=watched) {
            QMouseEvent routed(QEvent::MouseMove,target->mapFromGlobal(move->globalPosition()),move->globalPosition(),
                               move->button(),move->buttons(),move->modifiers(),move->pointingDevice());
            routed.setTimestamp(move->timestamp());
            QCoreApplication::sendEvent(target,&routed);
            return true;
        }
    }
    if(!m_menuWindows.isEmpty() && event->type()==QEvent::MouseButtonPress) {
        const auto point=static_cast<QMouseEvent*>(event)->globalPosition().toPoint();
        bool inside=false;
        for(const auto &window:m_menuWindows)if(window && window->isVisible() && window->geometry().contains(point))inside=true;
        if(!inside) {
            const auto windows=m_menuWindows;
            for(const auto &window:windows)if(window && window->isVisible())window->close();
            return true;
        }
    }
    if(event->type()==QEvent::KeyPress && static_cast<QKeyEvent*>(event)->key()==Qt::Key_Escape) {
        for(const auto &window:m_panelFlyouts)if(window && window->isVisible() && watched==window) {window->close();return true;}
    }
    if(event->type()==QEvent::DragEnter || event->type()==QEvent::DragMove || event->type()==QEvent::Drop) {
        const auto *drop=static_cast<QDropEvent*>(event);
        if(drop->mimeData()->hasFormat("application/x-drawverse-panel") || drop->mimeData()->hasFormat("application/x-drawverse-tool-strip")) {
#ifdef Q_OS_MACOS
            const bool suppressed=drop->modifiers().testFlag(Qt::MetaModifier);
#else
            const bool suppressed=drop->modifiers().testFlag(Qt::ControlModifier);
#endif
            if(suppressed!=m_dockingSuppressed){m_dockingSuppressed=suppressed;emit dragModifiersChanged();}
        }
    }
    return false;
}
void WorkspaceManager::continueRestoredWindowDrag(QWindow *window,QPoint global,QPoint offset) {
    m_titleDrag.start(window,global,offset,m_pointerButtons.testFlag(Qt::LeftButton));
}
void WorkspaceManager::detachGroup(const QString &group) { dockPayload(payload(group,{},true),"floating"); }
void WorkspaceManager::detachPanel(const QString &group,const QString &panel) { dockPayload(payload(group,panel,false),"floating"); }
void WorkspaceManager::returnGroup(const QString &group) {
    if(group=="__canvas" || group=="__toolstrip") { dockPayload(payload(group,{},true),"main");return; }
    const int i=index(group); if(i<0) return;
    const auto home=m_groups[i].home;
    dockPayload(payload(group,{},true),home);
}
void WorkspaceManager::returnWindow(const QString &host) {
    if(host=="main") return;
    const auto ids=DockTree::leaves(m_docks.value(host));
    if(!ids.isEmpty() && std::all_of(ids.cbegin(),ids.cend(),[this](const auto &id){return index(id)>=0;})) {
        const auto home=m_groups[index(ids.first())].home;
        auto &legacy=home=="left"?m_leftCollapsed:m_rightCollapsed;
        if(legacy){for(const auto &g:m_groups)if(g.location==home)m_iconGroups.insert(g.id);legacy=false;}
        const auto tree=m_docks.take(host);m_windowGeometry.remove(host);
        for(const auto &id:ids)m_groups[index(id)].location=home;
        auto &main=m_docks["main"];const bool before=home=="left";
        main=DockTree::split(before?tree:main,before?main:tree,"horizontal",before?.25:.75);
        syncToolsLocation();emit groupsChanged();return;
    }
    for(const auto &id:ids) returnGroup(id);
}
QString WorkspaceManager::addCustomPanel(const QString &title,const QString &kind) {
    if(m_panels.size()>=64 || (kind!="palette" && kind!="brush")) return {};
    const QString id=newId(); const QString name=title.trimmed().left(80);
    m_panels.insert(id,{{"title",name.isEmpty()?QStringLiteral("自定义面板"):name},{"kind",kind},{"custom",true},{"content",QString()}});
    // Add a tab rather than an unbounded number of dock columns.
    for(auto &g:m_groups) if(g.location=="right") { g.panels.append(id); g.active=id; emit groupsChanged(); return id; }
    const auto group=newId();m_groups.append({group,"right",{id},id,{100,100,320,440}});addDock(group,"right",{},"after");emit groupsChanged();return id;
}
QRect WorkspaceManager::safeGeometry(QRect rect,int minimumWidth) const {
    rect.setWidth(std::clamp(rect.width(),minimumWidth,1200)); rect.setHeight(std::clamp(rect.height(),60,1200));
    QScreen *screen=QGuiApplication::screenAt(rect.center()); if(!screen) screen=QGuiApplication::primaryScreen();
    if(screen) {
        const QRect available=screen->availableGeometry();
        rect.setSize(rect.size().boundedTo(available.size()));
        rect.moveLeft(std::clamp(rect.x(),available.left(),available.right()-rect.width()+1));
        rect.moveTop(std::clamp(rect.y(),available.top(),available.bottom()-rect.height()+1));
    }
    return rect;
}
void WorkspaceManager::updateGeometry(const QString &id,int x,int y,int w,int h) {
    const int i=index(id); if(i>=0) m_groups[i].geometry=QRect(x,y,std::clamp(w,150,1200),std::clamp(h,60,1200));
    if(m_windowGeometry.contains(id)) {
        if(DockTree::leaves(m_docks.value(id))==QStringList{"__toolstrip"}) {setToolStripWidth(w-2);w=m_toolWidth+2;}
        const auto next=QRect(x,y,std::clamp(w,36,3000),std::clamp(h,60,2000));const auto previous=m_windowGeometry.value(id);
        for(const auto &group:DockTree::leaves(m_docks.value(id))) {
            if(next.width()!=previous.width() && !isIconGroup(group))m_retainedWidths.remove(group);
            if(next.height()!=previous.height())m_retainedHeights.remove(group);
        }
        m_windowGeometry[id]=next;
        if(hostFor("__toolstrip")==id) {m_toolPosition={x,y};emit toolStripChanged();}
    }
}
QByteArray WorkspaceManager::layoutBytes() const {
    QJsonArray groups;
    for(const auto &g:m_groups) groups.append(QJsonObject{{"id",g.id},{"location",g.location},{"panels",QJsonArray::fromStringList(g.panels)},
                                                        {"active",g.active},{"home",g.home},{"collapsed",false},{"dockHeight",g.dockHeight},{"x",g.geometry.x()},{"y",g.geometry.y()},{"width",g.geometry.width()},{"height",g.geometry.height()}});
    QJsonObject panels; for(auto it=m_panels.cbegin();it!=m_panels.cend();++it) panels.insert(it.key(),QJsonObject::fromVariantMap(it.value()));
    QJsonObject docks,windows;
    QJsonObject panelViews;
    for(auto it=m_panelViews.cbegin();it!=m_panelViews.cend();++it)panelViews.insert(it.key(),QJsonObject{{"width",it->size.width()},{"height",it->size.height()},{"offset",it->offset}});
    for(auto it=m_docks.cbegin();it!=m_docks.cend();++it) docks.insert(it.key(),it.value());
    for(auto it=m_windowGeometry.cbegin();it!=m_windowGeometry.cend();++it) { const auto r=it.value();windows.insert(it.key(),QJsonObject{{"x",r.x()},{"y",r.y()},{"width",r.width()},{"height",r.height()}}); }
    const QJsonObject layout{{"version",6},{"iconGroups",QJsonArray::fromStringList(m_iconGroups.values())},{"docks",docks},{"windows",windows},{"groups",groups},{"panels",panels},{"uiRevision",m_uiRevision},{"leftWidth",m_leftWidth},{"rightWidth",m_rightWidth},{"leftCollapsed",m_leftCollapsed},{"rightCollapsed",m_rightCollapsed},{"toolsFloating",m_toolsFloating},{"toolX",m_toolPosition.x()},{"toolY",m_toolPosition.y()}};
    QJsonObject heights;for(auto it=m_retainedHeights.cbegin();it!=m_retainedHeights.cend();++it)if(index(it.key())>=0)heights.insert(it.key(),it.value());
    QJsonObject widths;for(auto it=m_retainedWidths.cbegin();it!=m_retainedWidths.cend();++it)if(index(it.key())>=0)widths.insert(it.key(),it.value());
    auto saved=layout;saved.insert("panelViews",panelViews);saved.insert("toolWidth",m_toolWidth);saved.insert("retainedHeights",heights);saved.insert("retainedWidths",widths);
    return QJsonDocument(saved).toJson(QJsonDocument::Compact);
}
void WorkspaceManager::saveLayout() const {
    QSettings settings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse");
    if(m_settingsFile.isEmpty())settings.setValue("workspace",layoutBytes());
    else { QSettings file(m_settingsFile,QSettings::IniFormat);file.setValue("workspace",layoutBytes()); }
}
QVariantMap WorkspaceManager::presets() const {
    if(m_settingsFile.isEmpty())return QSettings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse").value("workspacePresets").toMap();
    return QSettings(m_settingsFile,QSettings::IniFormat).value("workspacePresets").toMap();
}
QStringList WorkspaceManager::layoutNames() const {return presets().keys();}
bool WorkspaceManager::editLayout(const QString &oldName,const QString &newName,bool remove) {
    auto items=presets();
    const auto name=newName.trimmed();
    if(!oldName.isEmpty() && !items.contains(oldName))return false;
    if(remove){
        if(!items.remove(oldName))return false;
    }else{
        if(name.isEmpty() || name.size()>48 || name==QStringLiteral("默认布局") ||
           name==QStringLiteral("自定义布局设置") || items.contains(name))return false;
        const auto data=oldName.isEmpty()?layoutBytes():items.take(oldName).toByteArray();
        if(data.isEmpty() || data.size()>5*1024*1024)return false;
        items.insert(name,data);
    }
    auto write=[&](QSettings &settings){
        settings.setValue("workspacePresets",items);settings.sync();
        return settings.status()==QSettings::NoError;
    };
    bool ok;
    if(m_settingsFile.isEmpty()){QSettings settings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse");ok=write(settings);}
    else {QSettings file(m_settingsFile,QSettings::IniFormat);ok=write(file);}
    if(ok)emit layoutNamesChanged();
    return ok;
}
bool WorkspaceManager::applyLayout(const QString &name){
    if(dragging() || m_canvasAdjusting)return false;
    if(!loadLayoutBytes(presets().value(name).toByteArray()))return false;
    emit toolStripChanged();emit layoutChanged();return true;
}
bool WorkspaceManager::restoreLayout() {
    QSettings settings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse");
    QByteArray bytes;
    if(m_settingsFile.isEmpty()) bytes=settings.value("workspace").toByteArray();
    else { QSettings file(m_settingsFile,QSettings::IniFormat); bytes=file.value("workspace").toByteArray(); }
    return loadLayoutBytes(bytes);
}
bool WorkspaceManager::loadLayoutBytes(const QByteArray &bytes){
    if(bytes.isEmpty() || bytes.size()>5*1024*1024) return false;
    const auto root=QJsonDocument::fromJson(bytes).object();
    const auto panels=root.value("panels").toObject(); const auto groups=root.value("groups").toArray();
    if(!QList<int>{1,2,3,4,5,6}.contains(root.value("version").toInt()) || panels.size()>64 || panels.size()<5 || groups.isEmpty() || groups.size()>64) return false;
    QHash<QString,QVariantMap> restoredPanels;
    for(auto it=panels.begin();it!=panels.end();++it) {
        const auto p=it.value().toObject().toVariantMap(); const auto kind=p.value("kind").toString();
        if(it.key().size()>128 || p.value("title").toString().size()>80 || p.value("content").toString().size()>65536 ||
           !QStringList{"color","brush","layers","history","navigator","notes","palette","brush-settings"}.contains(kind)) return false;
        restoredPanels.insert(it.key(),p);
    }
    for(const auto &id:QStringList{"color","brush","layers","history","navigator"}) if(!restoredPanels.contains(id) || restoredPanels[id].value("kind")!=id) return false;
    QList<Group> restored; QSet<QString> seen,groupIds;
    for(const auto &entry:groups) {
        const auto object=entry.toObject(); Group g;
        g.id=object.value("id").toString(); g.location=object.value("location").toString(); g.active=object.value("active").toString();
        if(g.id.isEmpty() || g.id=="__canvas" || g.id=="__toolstrip" || g.id=="main" || g.id.size()>128 || groupIds.contains(g.id) || !QStringList{"left","right","center","floating","hidden"}.contains(g.location)) return false;
        groupIds.insert(g.id);
        for(const auto &p:object.value("panels").toArray()) {
            const auto id=p.toString(); if(!restoredPanels.contains(id) || seen.contains(id)) return false;
            seen.insert(id); g.panels.append(id);
        }
        if(g.panels.isEmpty() || !g.panels.contains(g.active)) return false;
        g.home=object.value("home").toString(g.location=="left"?"left":"right");
        if(g.home!="left" && g.home!="right") return false;
        g.collapsed=object.value("collapsed").toBool(false);
        g.dockHeight=std::clamp(object.value("dockHeight").toInt(320),100,2000);
        g.geometry=safeGeometry({object.value("x").toInt(),object.value("y").toInt(),object.value("width").toInt(320),object.value("height").toInt(440)});
        restored.append(g);
    }
    if(seen.size()!=restoredPanels.size()) return false;
    // Validate the entire old layout first, then remove retired notes without
    // resetting unrelated panel groups or their floating window geometry.
    bool migrated=root.value("version").toInt()!=6;
    for(auto it=restoredPanels.begin();it!=restoredPanels.end();) {
        if(it.value().value("kind")=="notes") { it=restoredPanels.erase(it); migrated=true; }
        else ++it;
    }
    for(auto it=restored.begin();it!=restored.end();) {
        auto &g=*it;
        g.panels.removeIf([&](const QString &id) { return !restoredPanels.contains(id); });
        if(g.panels.isEmpty()) { it=restored.erase(it); continue; }
        if(!g.panels.contains(g.active)) g.active=g.panels.first();
        ++it;
    }
    if(!restoredPanels.contains("brush-settings")) {
        restoredPanels.insert("brush-settings",{{"title",QStringLiteral("画笔设置")},{"kind","brush-settings"}});
        for(auto &g:restored)if(g.panels.contains("brush")){g.panels.append("brush-settings");break;}
        migrated=true;
    }
    QMap<QString,DockTree::Node> docks;QHash<QString,QRect> windows;
    if(root.value("version").toInt()>=5) {
        const auto savedDocks=root.value("docks").toObject(),savedWindows=root.value("windows").toObject();
        if(!savedDocks.contains("main") || savedDocks.size()>67 || savedWindows.size()!=savedDocks.size()-1) return false;
        QSet<QString> allowed{"__canvas","__toolstrip"},seenLeaves,splitIds;
        for(const auto &g:restored) if(g.location!="hidden") allowed.insert(g.id);
        for(auto it=savedDocks.constBegin();it!=savedDocks.constEnd();++it) {
            if(it.key().isEmpty() || it.key().size()>128 || !it.value().isObject() ||
               !DockTree::validate(it.value().toObject(),allowed,seenLeaves,splitIds)) return false;
            const auto ids=DockTree::leaves(it.value().toObject());
            if(it.key()!="main" && (ids.isEmpty() || !savedWindows.contains(it.key()))) return false;
            for(const auto &id:ids) for(const auto &g:restored) if(g.id==id && ((it.key()=="main")== (g.location=="floating"))) return false;
            docks.insert(it.key(),it.value().toObject());
            if(it.key()!="main") {
                const auto geometry=savedWindows.value(it.key()).toObject();
                if(geometry.isEmpty() || !geometry.value("x").isDouble() || !geometry.value("y").isDouble() ||
                   geometry.value("width").toInt()<36 || geometry.value("width").toInt()>3000 ||
                   geometry.value("height").toInt()<60 || geometry.value("height").toInt()>2000) return false;
                auto r=safeGeometry({geometry.value("x").toInt(),geometry.value("y").toInt(),geometry.value("width").toInt(320),geometry.value("height").toInt(440)},36);
                if(ids==QStringList{"__toolstrip"}) r.setWidth(std::clamp(root.value("toolWidth").toInt(36),36,72)+2);
                windows.insert(it.key(),r);
            }
        }
        if(seenLeaves!=allowed) return false;
    }
    QSet<QString> icons;
    if(root.value("version").toInt()==6) {
        if(!root.value("iconGroups").isArray())return false;
        for(const auto &v:root.value("iconGroups").toArray()) {
            const auto id=v.toString();if(!groupIds.contains(id) || icons.contains(id))return false;icons.insert(id);
        }
        if(!DockTree::leaves(docks.value("main")).contains("__canvas"))return false;
    } else if(root.value("version").toInt()==5) {
        // Separate the old single canvas from any mixed utility floating tree.
        const bool inMain=DockTree::leaves(docks.value("main")).contains("__canvas");
        for(auto it=docks.begin();it!=docks.end();) {
            if(it.key()!="main")DockTree::remove(it.value(),"__canvas");
            if(it.key()!="main" && it.value().isEmpty()){windows.remove(it.key());it=docks.erase(it);}else ++it;
        }
        if(!inMain)docks["main"]=DockTree::split(docks.value("main"),DockTree::leaf("__canvas"),"horizontal",.25);
    }
    for(auto &g:restored)if(g.collapsed){icons.insert(g.id);g.collapsed=false;migrated=true;}
    m_iconGroups=icons;
    m_panels=restoredPanels; m_groups=restored;
    m_retainedHeights.clear();
    const auto heights=root.value("retainedHeights").toObject();
    for(auto it=heights.begin();it!=heights.end();++it) {
        const auto height=it.value().toDouble(-1);
        if(groupIds.contains(it.key()) && std::isfinite(height) && height>0 && height<=4000)m_retainedHeights.insert(it.key(),height);
    }
    m_retainedWidths.clear();
    const auto widths=root.value("retainedWidths").toObject();
    for(auto it=widths.begin();it!=widths.end();++it) {
        const auto width=it.value().toDouble(-1);
        if(groupIds.contains(it.key()) && std::isfinite(width) && width>0 && width<=4000)m_retainedWidths.insert(it.key(),width);
    }
    m_panelViews.clear();
    const auto views=root.value("panelViews").toObject();
    for(auto it=views.constBegin();it!=views.constEnd();++it) {
        const auto view=it.value().toObject();const int w=view.value("width").toInt(-1),h=view.value("height").toInt(-1),offset=view.value("offset").toInt(5000);
        if(m_panels.contains(it.key()) && w>=60 && w<=3000 && h>=60 && h<=2000 && std::abs(qint64(offset))<=4000)m_panelViews.insert(it.key(),{{w,h},offset});
    }
    m_toolWidth=std::clamp(root.value("toolWidth").toInt(36),36,72);
    m_uiRevision=root.value("uiRevision").toInt(0);
    m_leftWidth=std::clamp(root.value("leftWidth").toInt(180),150,520);
    m_rightWidth=std::clamp(root.value("rightWidth").toInt(190),190,520);
    m_leftCollapsed=root.value("leftCollapsed").toBool(false);
    m_rightCollapsed=root.value("rightCollapsed").toBool(false);
    updateToolStripPosition(root.value("toolX").toInt(100),root.value("toolY").toInt(100));
    m_toolsFloating=root.value("toolsFloating").toBool(false);emit toolStripChanged();
    if(root.value("version").toInt()>=5) {m_docks=docks;m_windowGeometry=windows;syncToolsLocation();}
    else initializeDocks();
    const auto oldIcons=m_iconGroups;
    for(const auto &id:oldIcons)for(const auto &member:columnGroups(id))m_iconGroups.insert(member);
    migrated=migrated || oldIcons!=m_iconGroups;
    for(auto it=m_docks.cbegin();it!=m_docks.cend();++it) {
        if(it.key()=="main")continue;
        const auto ids=DockTree::leaves(it.value());
        if(!std::any_of(ids.cbegin(),ids.cend(),[this](const auto &id){return isIconGroup(id);}))continue;
        if(std::any_of(ids.cbegin(),ids.cend(),[this](const auto &id){return index(id)>=0 && !m_retainedWidths.contains(id);})) {
            // Older layouts saved the expanded host width even when its panes were folded.
            // Reconstruct missing expansion sizes before compacting that saved host.
            const auto flags=m_iconGroups;const auto rememberedWidths=m_retainedWidths,rememberedHeights=m_retainedHeights;
            for(const auto &id:ids)m_iconGroups.remove(id);
            retainDockSizes(it.key());m_iconGroups=flags;
            for(auto entry=rememberedWidths.cbegin();entry!=rememberedWidths.cend();++entry)m_retainedWidths.insert(entry.key(),entry.value());
            for(auto entry=rememberedHeights.cbegin();entry!=rememberedHeights.cend();++entry)m_retainedHeights.insert(entry.key(),entry.value());
            migrated=true;
        }
        const auto width=m_windowGeometry.value(it.key()).width();fitFloatingDockWidth(it.key());
        migrated=migrated || width!=m_windowGeometry.value(it.key()).width();
    }
    emit dockMetricsChanged();
    if(migrated) saveLayout();
    emit groupsChanged(); return true;
}

void WorkspaceManager::setCanvasAdjusting(bool value){
    if(value==m_canvasAdjusting)return;
    if(value){m_canvasSavedIcons=m_iconGroups;for(const auto &g:m_groups)m_iconGroups.insert(g.id);}
    else {m_iconGroups=m_canvasSavedIcons;m_canvasSavedIcons.clear();}
    m_canvasAdjusting=value;emit canvasAdjustingChanged();emit groupsChanged();emit dockMetricsChanged();emit layoutChanged();
}
