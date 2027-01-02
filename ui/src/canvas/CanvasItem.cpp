#include "platform/InteractionTrace.h"
#include "canvas/CanvasItem.h"
#include "canvas/CanvasPresentationObservation.h"
#include "canvas/LiquifyPreviewNode.h"
#include "canvas/ResidentPreviewTextures.h"
#include "canvas/CompositionNode.h"
#include "platform/TabletInput.h"
#include <QQuickWindow>
#include <QSGSimpleTextureNode>
#include <QTabletEvent>
#include <QMouseEvent>
#include <QWheelEvent>
#include <QKeyEvent>
#include <QHoverEvent>
#include <QGuiApplication>
#include <QPointingDevice>
#include <QScreen>
#include <QScopeGuard>
#include <QLineF>
#include <algorithm>
#include <cmath>
#ifdef Q_OS_WIN
#include <QtCore/qt_windows.h>
#include "RawMouseQueue.h"
#endif

namespace {
constexpr qreal maximumCanvasZoom = 15.0;
std::atomic<quint64> nextCompositionEpoch{1};
class CanvasNode final : public QSGNode {
public:
    ~CanvasNode() override { delete image;for(auto *tile:overview)delete tile;delete overviewTexture; }
    std::array<QSGSimpleTextureNode*,4> overview{};
    QSGTexture *overviewTexture=nullptr;
    qint64 overviewKey=0;
    qint64 imageKey = 0;
    QSGSimpleTextureNode *image=nullptr;
    LiquifyPreviewNode *preview=nullptr;
    CompositionNode *composition=nullptr;
    quint64 compositionEpoch=0;
    quint64 displayedRevision=0;
    quint64 generation=0;
    LiquifyPreviewNode *moveWarmup=nullptr;
    std::array<std::shared_ptr<ResidentPreviewTextures>,2> sources{};
    std::shared_ptr<ResidentPreviewTextures> preparedSource;
};
// Application-wide space-pan hold: the canvas that owns keyboard focus raises it, every canvas observes it.
bool spaceHeld=false;
QPointer<CanvasItem> tabletCursorOwner;
// Contact capture outlives hover ownership when a stroke crosses a canvas edge.
QPointer<CanvasItem> tabletContactOwner;
Qt::KeyboardModifiers shortcutModifiersFromSystem() {
#ifdef Q_OS_WIN
    Qt::KeyboardModifiers modifiers;
    if(GetAsyncKeyState(VK_CONTROL)&0x8000)modifiers|=Qt::ControlModifier;
    if(GetAsyncKeyState(VK_MENU)&0x8000)modifiers|=Qt::AltModifier;
    return modifiers;
#else
    return QGuiApplication::queryKeyboardModifiers();
#endif
}
}

CanvasItem::CanvasItem(QQuickItem *parent) : QQuickItem(parent) {
#ifdef Q_OS_WIN
    if(qEnvironmentVariableIntValue("DV_RAW_MOUSE")==1)RawMouseQueue::instance();
#endif
    connect(CompositionNode::budgetNotifier(),&CompositionBudgetNotifier::resourcesReleased,this,[this]{
        if(m_compositionFailed && m_compositionFailureReason.contains("process/in-flight"))refresh();
    });
    setFlag(ItemHasContents); setAcceptedMouseButtons(Qt::LeftButton | Qt::MiddleButton);
    connect(this,&CanvasItem::guideOptionsChanged,this,&CanvasItem::refreshBrushCursor);
    setCursor(Qt::CrossCursor);setAcceptHoverEvents(true);qApp->installEventFilter(this);
#ifdef Q_OS_WIN
    if(QGuiApplication::platformName()=="windows")m_capsLock=(GetKeyState(VK_CAPITAL)&1)!=0;
#endif
    setClip(true); m_clock.start();
    m_navigationClock.start();m_navigationTimer.setInterval(8);
    connect(&m_navigationTimer,&QTimer::timeout,this,&CanvasItem::animateNavigation);
    m_tabletCursorRefresh.setSingleShot(true);m_tabletCursorRefresh.setInterval(0);
    connect(&m_tabletCursorRefresh,&QTimer::timeout,this,[this]{
        if(tabletCursorOwner==this && m_observedWindow && m_cursorInside && isVisible() && isEnabled() && m_interactive)
            m_observedWindow->setCursor(cursor());
    });
    m_pickRetry.setInterval(2);
    m_pickRetry.setTimerType(Qt::PreciseTimer);
    connect(&m_pickRetry,&QTimer::timeout,this,&CanvasItem::refreshPendingSample);
    m_mousePoseDeadline.setSingleShot(true);
    m_mousePoseDeadline.setInterval(16);
    connect(&m_mousePoseDeadline,&QTimer::timeout,this,[this]{
        if(m_mousePosePending)refreshBrushCursor();
    });
    m_poseRetry.setInterval(16);connect(&m_poseRetry,&QTimer::timeout,this,&CanvasItem::refreshBrushCursor);
    m_shortcutStateTimer.setInterval(16);
    connect(&m_shortcutStateTimer,&QTimer::timeout,this,&CanvasItem::refreshShortcutCursor);
    m_liquifyTimer.setInterval(16);
    connect(&m_liquifyTimer,&QTimer::timeout,this,[this]{if(!m_stroke || !m_client || !m_client->liquifyActive() || !isEnabled() || !isVisible()){m_liquifyTimer.stop();return;}m_client->liquifyTick();});
    m_viewTimer.setSingleShot(true); m_viewTimer.setInterval(16);
    connect(&m_viewTimer, &QTimer::timeout, this, &CanvasItem::requestView);
    connect(this, &CanvasItem::viewChanged, this, [this] { if(m_compositionPacket)requestView(); else if (!m_viewTimer.isActive()) m_viewTimer.start(); });
    connect(this,&CanvasItem::viewChanged,this,[this]{if(m_havePoseSample && (!m_client || !m_client->drawing()))m_poseSample.position=documentPoint(m_cursorPosition);refreshBrushCursor();});
    const auto observeWindow=[this](QQuickWindow *window) {
        if(m_tablet)mouseUngrabEvent();
        resetCursorSample();
        cancelLayerMove("move.cancel.windowChanged");stopNavigation();
        setTabletWindowCursor(false);
        if (m_observedWindow) { m_observedWindow->removeEventFilter(this); disconnect(m_observedWindow, nullptr, this, nullptr); }
        m_mousePosePending=false;
        m_observedWindow = window;
        resetCompositionDevice();
        if (window) {
            // GUI thread, before scene graph sync. Keep every paint sample
            // but evaluate the cursor and its QML bindings once per frame.
            connect(window,&QQuickWindow::afterAnimating,this,[this]{
                if(m_mousePosePending)refreshBrushCursor();
            });
            connect(window, &QQuickWindow::screenChanged, this, &CanvasItem::observeScreen);
            connect(window,&QQuickWindow::sceneGraphInitialized,this,[this]{emit gpuDisplayChanged();refresh();},Qt::QueuedConnection);
            connect(window,&QQuickWindow::sceneGraphInvalidated,this,[this]{
                resetCompositionDevice();refresh();
            },Qt::QueuedConnection);
            connect(window,&QQuickWindow::frameSwapped,this,[this]{
                if(m_moveWarmupPending && m_movePreparation && m_movePreparation->uploads->load()){
                    m_moveWarmupPending=false;update();
                }
            });
        }
        emit gpuDisplayChanged();
        observeScreen(window ? window->screen() : nullptr);
        m_viewTimer.start();
    };
    connect(this, &QQuickItem::windowChanged, this, observeWindow);
    connect(this,&QQuickItem::enabledChanged,this,[this] {if(!isEnabled()){if(m_tablet)mouseUngrabEvent();resetCursorSample();cancelLayerMove("move.cancel.disabled");stopNavigation();endPicking();setTabletWindowCursor(false);}});
    connect(this,&QQuickItem::visibleChanged,this,[this] {
        if(!isVisible()){if(m_tablet)mouseUngrabEvent();resetCursorSample();cancelLayerMove("move.cancel.hidden");stopNavigation();endPicking();setTabletWindowCursor(false);}
        // A final CPU frame may have arrived while hidden. Showing the item
        // must restart its own display request, even with no further metadata
        // or frame publication to call refresh(). Queue outside QML bindings.
        QMetaObject::invokeMethod(this,[this]{refresh();m_viewTimer.start();},Qt::QueuedConnection);
    });
    observeWindow(window());
}
void CanvasItem::observeScreen(QScreen *screen) {
    disconnect(m_dpiConnection);
    if (screen) m_dpiConnection = connect(screen, &QScreen::logicalDotsPerInchChanged, this, [this] { m_viewTimer.start(); });
    m_viewTimer.start();
}
CanvasItem::~CanvasItem() {
    // QQuickItem's base destructor can publish window/visibility changes after
    // our timer members have been destroyed. Do not run constructor callbacks then.
    disconnect(this,nullptr,this,nullptr);
    if(m_tablet)mouseUngrabEvent();
    cancelLayerMove("move.cancel.destroyed");
    setTabletWindowCursor(false);
    qApp->removeEventFilter(this);
    if (m_observedWindow) m_observedWindow->removeEventFilter(this);
    if (m_client && m_syncPassive) m_client->setSyncOutputSize(this,{});
    else if (m_client && !m_interactive && !m_previewPart) m_client->requestViewport(1, {}, {}, false);
    if(m_client && m_interactive && !m_previewPart)m_client->setCompositionDevice(m_compositionEpoch,false);
    if(m_client && m_interactive && !m_previewPart){m_client->releasePickingView();m_client->setCpuSamplingRequired(false);}
}
void CanvasItem::setClient(PaintCoreClient *client) {
    if (m_client == client) return;
    if(m_tablet)mouseUngrabEvent();
    cancelLayerMove("move.cancel.clientChanged");
    if(m_client && m_interactive && !m_previewPart)m_client->setCompositionDevice(m_compositionEpoch,false);
    resetCompositionDevice();
    stopNavigation();m_displayDocumentSize={};m_pendingDocumentSize={};m_sizeRevision=0;m_image={};m_overview={};m_residentPreview={};m_movePreparation={};m_moveWarmupPending=false;m_compositionPacket.reset();m_compositionFailed=false;m_compositionFailureReason.clear();
    emit residentPresentationChanged();
    setTabletWindowCursor(false);
    endPicking(true);
    if(m_client && m_interactive && !m_previewPart){m_client->releasePickingView();m_client->setCpuSamplingRequired(false);}
    if (m_client) disconnect(m_client, nullptr, this, nullptr);
    m_poseRetry.stop();resetCursorSample();m_client = client; m_fitPending = true;
    if (client) {
        connect(client, &PaintCoreClient::liquifyOptionsChanged,this,&CanvasItem::refreshBrushCursor);
        connect(client, &PaintCoreClient::stateChanged,this,&CanvasItem::refreshBrushCursor);
        connect(client, &PaintCoreClient::brushCursorImageChanged,this,&CanvasItem::refreshBrushCursor);
        connect(client, &PaintCoreClient::brushCursorPreferencesChanged,this,&CanvasItem::refreshBrushCursor);
        connect(client, &PaintCoreClient::frameChanged, this, &CanvasItem::refresh);
        connect(client, &PaintCoreClient::computeChanged, this, [this]{
            emit gpuDisplayChanged();refresh();refreshBrushCursor();
        });
        connect(client,&PaintCoreClient::movePreparationChanged,this,[this]{
            m_movePreparation=m_client?m_client->movePreparation():ResidentPreviewAssetsPtr{};
            m_moveWarmupPending=m_movePreparation && m_movePreparation->uploads->load()==0;
            update();
        });
        connect(client, &PaintCoreClient::brushChanged, this, [this] { cancelSelectionDrag();if(m_picking && !m_altHeld && !m_client->eyedropperTool())endPicking();refreshBrushCursor(); });
        connect(client, &PaintCoreClient::stateChanged, this, [this] { refresh(); emit viewChanged(); });
        connect(client, &PaintCoreClient::samplingRingEnabledChanged, this, &CanvasItem::refreshBrushCursor);
        connect(client, &QObject::destroyed, this, [this] { m_client = nullptr;endPicking();refreshBrushCursor(); });
        refresh();
    }
    refreshBrushCursor();emit clientChanged();
}
void CanvasItem::setSyncActive(bool active) {
    if (active == m_interactive) return;
    stopNavigation();
    m_syncPassive = !active;
    if (active && m_client) m_client->setSyncOutputSize(this,{});
    if (!active) resetCompositionDevice();
    setInteractive(active);
    requestView();
}

void CanvasItem::setInteractive(bool enabled) {
    if(!enabled){if(m_tablet)mouseUngrabEvent();resetCursorSample();cancelLayerMove("move.cancel.interactiveDisabled");endPicking();setTabletWindowCursor(false);}
    if(!enabled && m_client && m_interactive && !m_previewPart)m_client->setCpuSamplingRequired(false);
    m_interactive = enabled; setAcceptedMouseButtons(enabled ? Qt::LeftButton | Qt::MiddleButton : Qt::NoButton);
    if (!m_syncPassive && !enabled) m_fitPending = true;
    refresh();refreshBrushCursor(); emit interactiveChanged(); emit viewChanged();
}
QRectF CanvasItem::brushCursorRect() const {
    const qreal radius=m_client?(m_client->liquifyActive()?m_client->liquifySize()*.5:m_client->brushLibrary()->cursorSimple()?m_client->baseCursorPose().radius:m_pose.radius)*m_zoom:0;
    return {m_cursorPosition-QPointF(radius,radius),QSizeF(radius*2,radius*2)};
}
QRectF CanvasItem::secondaryCursorRect() const {
    const auto radius=m_client?m_pose.secondaryRadius*m_zoom:0;
    return {m_cursorPosition-QPointF(radius,radius),QSizeF(radius*2,radius*2)};
}
bool CanvasItem::secondaryCursorVisible() const {
    return brushCursorVisible() && m_client && !m_client->eraser() && !m_client->smudgeTool() && !m_client->liquifyActive() && (m_client->brushLibrary()->cursorOutline() || m_client->brushLibrary()->cursorImage()) && m_client->brushLibrary()->cursorComposite() && m_pose.ready && m_pose.secondary;
}
bool CanvasItem::brushCursorVisible() const {
    if(m_guideEditing)return false;
    if(m_client && !m_client->liquifyActive()){
        const auto *library=m_client->brushLibrary();
        if((!library->cursorOutline() && !library->cursorCenter() && !(library->cursorImage() && !library->cursorSimple() && !m_client->cursorTipImage().isEmpty())) || (library->cursorHoverOnly() && m_client->drawing()))return false;
    }
    // Alt is the eyedropper: the pointer becomes a crosshair and the brush ring goes away, so the
    // user can see exactly which pixel will be sampled.
    const auto shortcut=shortcutCursorModifiers();
    return m_cursorInside && !(m_client && m_client->transformActive()) && !m_capsLock && !shortcut.testFlag(Qt::AltModifier) && !shortcut.testFlag(Qt::ControlModifier) && !m_moving && m_interactive && m_client && (m_client->liquifyActive() || (!m_client->eyedropperTool() && !m_client->bucketTool() && !m_client->moveTool() && !m_client->selectionTool())) && !m_space && !spaceHeld && !m_panning && isVisible();
}
bool CanvasItem::spaceDown() const {
#ifdef Q_OS_WIN
    return (GetAsyncKeyState(VK_SPACE)&0x8000)!=0;
#else
    return spacePanning();
#endif
}
bool CanvasItem::spacePanning() const { return m_space || spaceHeld; }
bool CanvasItem::eyedropperCursorVisible() const {
    const auto shortcut=shortcutCursorModifiers();
    return m_cursorInside && m_interactive && m_client && !m_client->liquifyActive() && (shortcut.testFlag(Qt::AltModifier) || m_client->eyedropperTool()) && !m_client->selectionTool()
        && !m_client->moveTool() && !spacePanning() && !m_panning && isVisible();
}
bool CanvasItem::samplingRingVisible() const {
    return m_picking && m_sampledColor.isValid() && m_client && m_client->samplingRingEnabled() && eyedropperCursorVisible() && documentRect().contains(m_cursorPosition);
}
void CanvasItem::beginPicking(QPointF local) {
    m_previousSampleColor=m_client->brushColor();m_picking=true;updatePicking(local);
}
void CanvasItem::updatePicking(QPointF local) {
    m_pendingSamplePoint=documentPoint(local);m_sampleGeneration=m_client->generation();m_sampleRevision=m_client->revision();
    m_pendingSampleColor=m_client->brushColor();m_pendingSample=true;updateSamplingDemand();
    m_cursorPosition=local;m_cursorInside=contains(local);
    // A pending pixel read must not hide the ring between two valid samples.
    const auto color=pickColorAt(local);
    if(color.isValid()){
        m_sampledColor=color;
        m_pendingSample=false;
        m_client->setBrushColor(color);
    }
    if(!QRectF(0,0,m_client->documentWidth(),m_client->documentHeight()).contains(m_pendingSamplePoint))m_pendingSample=false;
    refreshBrushCursor();
}
void CanvasItem::endPicking(bool cancel) {
    if(cancel)m_pendingSample=false;
    updateSamplingDemand();
    if(!m_picking)return;
    m_picking=false;m_tablet=false;m_sampledColor=QColor();emit brushCursorChanged();
    updateSamplingDemand();
}
void CanvasItem::updateSamplingDemand(){
    if(!m_client || !m_interactive || m_previewPart || !isVisible() || !m_pendingSample)m_pickRetry.stop();
    else if(!m_pickRetry.isActive())m_pickRetry.start();
    if(!m_client || !m_interactive || m_previewPart)return;
    if(!isVisible() || (!m_pendingSample && !m_picking))m_client->releasePickingView();
    m_client->setCpuSamplingRequired(isVisible() && (m_pendingSample || m_picking) &&
        (m_client->transformActive() || m_client->liquifyActive()));
}
void CanvasItem::refreshPendingSample(){
    if(!m_pendingSample || !m_client){m_pickRetry.stop();return;}
    if(m_sampleGeneration!=m_client->generation() || m_sampleRevision!=m_client->revision() || m_pendingSampleColor!=m_client->brushColor()){
        m_pendingSample=false;updateSamplingDemand();return;
    }
    const auto color=m_client->samplePickingPixel(m_pendingSamplePoint.x(),m_pendingSamplePoint.y());
    if(!color.isValid())return;
    m_pendingSample=false;
    if(m_picking){m_sampledColor=color;emit brushCursorChanged();}
    m_client->setBrushColor(color);updateSamplingDemand();
}
void CanvasItem::resetCursorSample(){m_havePoseSample=false;m_poseDirectionKnown=false;m_poseDevice.clear();}
void CanvasItem::setCursorSample(const InputSample &sample,const QPointingDevice *device,bool resetDirection){
    const auto generation=m_client?m_client->generation():0;
    if(resetDirection || m_poseDevice!=device || m_poseGeneration!=generation || (m_havePoseSample && m_poseSample.tool!=sample.tool))resetCursorSample();
    m_poseDevice=device;m_poseGeneration=generation;
    if(m_havePoseSample){const auto delta=sample.position-m_poseDirectionAnchor;if(std::hypot(delta.x(),delta.y())*m_zoom>=2.0){if(!m_poseDirectionKnown || !m_client || !m_client->drawing() || m_client->brushLibrary()->angleControl()!="initial-direction"){m_poseDirection=delta;m_poseDirectionKnown=true;}m_poseDirectionAnchor=sample.position;}}
    if(!m_havePoseSample)m_poseDirectionAnchor=sample.position;
    m_poseSample=sample;m_havePoseSample=true;
}
InputSample CanvasItem::tabletSample(QTabletEvent *e,QPointF local) const {
    InputSample s;s.position=documentPoint(local);s.pressure=static_cast<float>(e->pressure());s.tiltX=static_cast<float>(e->xTilt());s.tiltY=static_cast<float>(e->yTilt());s.rotation=static_cast<float>(e->rotation());s.tangentialPressure=static_cast<float>(e->tangentialPressure());s.buttons=static_cast<quint32>(e->buttons());s.tool=e->pointerType()==QPointingDevice::PointerType::Eraser?2:1;s.timestamp=static_cast<quint64>(m_clock.nsecsElapsed());s.capabilities=16;
    const auto cap=e->pointingDevice()->capabilities();if(cap.testFlag(QInputDevice::Capability::Pressure))s.capabilities|=1;else s.pressure=1;if(cap.testFlag(QInputDevice::Capability::XTilt)||cap.testFlag(QInputDevice::Capability::YTilt))s.capabilities|=2;if(cap.testFlag(QInputDevice::Capability::Rotation))s.capabilities|=4;if(cap.testFlag(QInputDevice::Capability::TangentialPressure))s.capabilities|=8;return s;
}
void CanvasItem::refreshBrushCursor() {
    m_mousePosePending=false;
    m_mousePoseDeadline.stop();
#ifdef Q_OS_WIN
    // Also resync after a change made in a popup or another window.
    m_capsLock=(GetKeyState(VK_CAPITAL)&1)!=0;
#endif
    InteractionTrace::Scope trace("refreshBrushCursor");
    m_cursorShortcutModifiers=readShortcutCursorModifiers();
    if(m_client && m_poseGeneration!=m_client->generation())resetCursorSample();
    if(m_client){m_pose=m_client->baseCursorPose();if(m_havePoseSample && brushCursorVisible() && !m_client->liquifyActive())m_pose=m_client->brushCursorPose(m_poseSample,m_poseDirection,m_poseDirectionKnown,m_client->drawing() && !m_client->brushLibrary()->cursorSimple());}
    if(m_client && !m_pose.ready && m_havePoseSample && brushCursorVisible() && !m_client->liquifyActive())m_poseRetry.start();else m_poseRetry.stop();
    if(InteractionTrace::enabled.load(std::memory_order_relaxed)){
        InteractionTrace::point("pose.ready",m_pose.ready);
        InteractionTrace::point("pose.angle",m_pose.angle);
        InteractionTrace::point("pose.base.angle",m_client?m_client->baseCursorPose().angle:0);
        InteractionTrace::point("pose.sample.x",m_poseSample.position.x());
        InteractionTrace::point("pose.sample.y",m_poseSample.position.y());
        InteractionTrace::point("pose.direction.x",m_poseDirection.x());
        InteractionTrace::point("pose.direction.y",m_poseDirection.y());
        InteractionTrace::point("pose.direction.known",m_poseDirectionKnown);
        InteractionTrace::point("pose.device",double(quintptr(m_poseDevice.data())));
        InteractionTrace::point("pose.canvas",double(quintptr(this)));
        InteractionTrace::point("pose.generation",double(m_poseGeneration));
        InteractionTrace::point("pose.tool",m_poseSample.tool);
        InteractionTrace::point("pose.radius",m_pose.radius);
        InteractionTrace::point("pose.roundness",m_pose.roundness);
        InteractionTrace::point("pose.visible",brushCursorVisible());
        InteractionTrace::point("pose.persistence_pending",m_client && m_client->brushLibrary()->persistencePending());
        InteractionTrace::point("pose.captured",m_client && m_client->drawing());
    }
    applyShortcutCursor();
}
void CanvasItem::setTabletWindowCursor(bool active) {
    if(active && m_observedWindow && m_interactive && isEnabled() && isVisible() && m_cursorInside) {
        if(tabletCursorOwner!=this) {
            if(tabletCursorOwner)tabletCursorOwner->setTabletWindowCursor(false);
            m_savedWindowCursor=m_observedWindow->cursor();tabletCursorOwner=this;
        }
        // Item cursors are normally resolved by Qt Quick mouse delivery; tablet-only
        // entry may never run that path. Scope the native cursor to this canvas.
        m_observedWindow->setCursor(cursor());
    } else if(tabletCursorOwner==this) {
        m_tabletCursorRefresh.stop();
        tabletCursorOwner.clear();
        if(!m_tablet)resetCursorSample();
        m_cursorInside=false;applyShortcutCursor();
        // Quick may already have hidden the mouse over this same canvas before
        // the pen acquired it. That Blank belongs to the outline just released.
        if(m_observedWindow)m_observedWindow->setCursor(m_savedWindowCursor.shape()==Qt::BlankCursor?cursor():m_savedWindowCursor);
    }
}
void CanvasItem::setSpacePanning(bool held) {
    // Space panning is application wide: every canvas reports the shared hold.
    const bool changed=(m_space || spaceHeld)!=(m_space || held);spaceHeld=held;
    if(changed)emit spacePanningChanged();
}
void CanvasItem::setKeySpace(bool held) {
    m_spaceReleaseTicks=0;
    // The focused canvas owns this half of the state; the global hold covers every other canvas.
    const bool changed=(m_space || spaceHeld)!=(held || spaceHeld);m_space=held;
    if(changed)emit spacePanningChanged();
}
namespace {
bool tabletHoverEvent(const QHoverEvent *event) {
    const auto *device=event->pointingDevice();
    return device && (device->type()==QInputDevice::DeviceType::Stylus || device->type()==QInputDevice::DeviceType::Airbrush);
}
}
void CanvasItem::updateTabletHover(QHoverEvent *event) {
    // Some tablet backends deliver only Quick hover events between strokes.
    // Keep device geometry from TabletMove, but always use the current position.
    m_penOwnsHover=true;
    m_penDevice=event->pointingDevice();
    InputSample sample=m_havePoseSample && m_poseDevice==event->pointingDevice() && m_poseSample.tool==(event->pointingDevice()->pointerType()==QPointingDevice::PointerType::Eraser?2u:1u)?m_poseSample:InputSample{};
    sample.position=documentPoint(event->position());sample.pressure=0;
    sample.tool=event->pointingDevice()->pointerType()==QPointingDevice::PointerType::Eraser?2:1;
    sample.capabilities|=16;sample.buttons=0;sample.timestamp=static_cast<quint64>(m_clock.nsecsElapsed());
    m_cursorInside=contains(event->position());m_cursorPosition=event->position();
    // Save the window cursor before setCursor() can make Quick resolve its
    // cached mouse target and replace the value we need to restore on handoff.
    setTabletWindowCursor(m_cursorInside);setCursorSample(sample,event->pointingDevice());refreshBrushCursor();
}
bool CanvasItem::ignoreCachedMouseHover(QHoverEvent *event) {
    if(tabletContactOwner && tabletContactOwner!=this)return true;
    // Qt Quick frame-sync hover has the primary mouse device and cached mouse
    // position even while Windows Ink is delivering current TabletMove events.
    // A real mouse event releases this ownership in eventFilter before Quick
    // constructs its hover; an unaccompanied hover must not take it from the pen.
    if(!m_penOwnsHover || tabletHoverEvent(event))return false;
    // Quick resolves the window cursor after hover delivery. Reassert ours once
    // that dispatch has returned, without generating another dirty frame.
    if(tabletCursorOwner==this && !m_tabletCursorRefresh.isActive())m_tabletCursorRefresh.start();
    return true;
}
void CanvasItem::hoverEnterEvent(QHoverEvent *event){
    if(ignoreCachedMouseHover(event) || m_tablet)return;
    if(tabletHoverEvent(event)){updateTabletHover(event);return;}
    setTabletWindowCursor(false);m_cursorInside=true;m_cursorPosition=event->position();setCursorSample(mouseSample(event->position(),Qt::NoButton),event->pointingDevice());refreshBrushCursor();
}
void CanvasItem::hoverMoveEvent(QHoverEvent *event){
    if(ignoreCachedMouseHover(event) || m_tablet)return;
    if(tabletHoverEvent(event)){updateTabletHover(event);return;}
    setTabletWindowCursor(false);m_cursorInside=true;m_cursorPosition=event->position();setCursorSample(mouseSample(event->position(),Qt::NoButton),event->pointingDevice());refreshBrushCursor();if(m_selecting && m_selectionKind==3)updateSelection(event->position(),event->modifiers());
}
void CanvasItem::hoverLeaveEvent(QHoverEvent *event){if(ignoreCachedMouseHover(event) || m_tablet)return;setTabletWindowCursor(false);resetCursorSample();m_cursorInside=false;refreshBrushCursor();}
void CanvasItem::resetCompositionDevice(){
    m_compositionEpoch=nextCompositionEpoch.fetch_add(1);m_compositionCounters->preciseTransform=0;m_compositionCounters->maxTextureEdge=0;
    m_compositionFailed=false;m_compositionFailureReason.clear();m_compositionPacket.reset();
    m_failedCompositionDemand=m_failedCompositionRelease=0;m_failedCompositionPreview=false;
}
quint64 CanvasItem::compositionDemand()const{
    if(!m_client)return ~quint64(0);
    const auto rows=m_client->layers();
    if(rows.size()>64 || m_client->documentWidth()>4096 || m_client->documentHeight()>4096)return ~quint64(0);
    QHash<quint64,QVariantMap> layers;
    for(const auto &row:rows){const auto layer=row.toMap();layers.insert(layer["id"].toULongLong(),layer);}
    int depth=0;bool clipped=false;
    for(const auto &row:rows){
        const auto layer=row.toMap();if(layer["mask"].toBool())continue;
        auto current=layer;bool visible=true;int steps=0;
        for(;;){
            visible&=current["visible"].toBool() && current["opacity"].toDouble()*current["fill"].toDouble()>0;
            const auto parent=current["parent"].toULongLong();if(!parent)break;
            if(++steps>16 || !layers.contains(parent))return ~quint64(0);
            current=layers.value(parent);
        }
        if(visible){depth=std::max(depth,layer["depth"].toInt()+int(layer["group"].toBool()));clipped|=layer["clipped"].toBool();}
    }
    const quint64 surfaces=quint64(clipped?5:2)*quint64(depth+1);
    const auto region=prefetchedDocumentRect();const auto dpr=window()?window()->devicePixelRatio():1.;
    const auto pixels=quint64(std::clamp(std::ceil(region.width()*m_zoom*dpr),0.,4096.))*
        quint64(std::clamp(std::ceil(region.height()*m_zoom*dpr),0.,4096.));
    return 68ull*1024*1024+quint64(m_client->documentWidth())*m_client->documentHeight()*16*surfaces+pixels*4;
}
void CanvasItem::retryCompositionIfPossible(){
    if(!m_compositionFailed || !m_client || m_client->drawing() || m_client->layerEditBusy() ||
       m_client->transformActive() || m_client->liquifyActive() || m_client->compositionHandoffRevision())return;
    const bool budget=m_compositionFailureReason.contains("budget");
    const bool released=m_compositionFailureReason.contains("process/in-flight") &&
        CompositionNode::releasedPayloadSerial()!=m_failedCompositionRelease;
    if((budget && (released || compositionDemand()<m_failedCompositionDemand)) || m_failedCompositionPreview){
        ++m_compositionRetries;resetCompositionDevice();
    }
}
void CanvasItem::compositionFallback(QString reason,CompositionPacketPtr packet){
    if(!packet || !m_client || packet->info.key.device_epoch!=m_compositionEpoch ||
       packet->info.key.document_generation!=m_client->generation())return;
    if(!reason.isEmpty()){
        m_compositionFailed=true;m_compositionPacket.reset();m_compositionFailureReason=reason;
        m_failedCompositionPreview=packet->preview;
        m_failedCompositionRelease=CompositionNode::releasedPayloadSerial();
        m_failedCompositionDemand=68ull*1024*1024+quint64(packet->info.document_width)*packet->info.document_height*16*
            quint64(packet->surfaceCount+(packet->transform && packet->transform->geometry.warp?1:0))+
            quint64(packet->pixels.width())*packet->pixels.height()*4;
        m_client->setCompositionDevice(m_compositionEpoch,false);
    }
    refresh();
}
void CanvasItem::refresh() {
    if (!m_client) return;
    if (m_syncPassive && !m_client->committedOverviewReady()) return;
    refreshPendingSample();
    if(m_previewPart){
        const auto next=m_client->residentPreview();
        const auto image=next?next->images[size_t(m_previewPart)]:QImage();
        const bool changed=m_image.cacheKey()!=image.cacheKey() || bool(m_residentPreview)!=bool(next) ||
            (m_residentPreview && next && m_residentPreview->sourceId!=next->sourceId);
        m_residentPreview=next;m_residentEditing=m_client->transformActive() || m_client->liquifyActive() || m_client->layerMoveActive();
        m_image=image;if(changed)update();
        return;
    }
    if(m_interactive && window()){m_client->setTransformPreviewDevice(m_compositionCounters);m_client->setResidentGpuPreviewAvailable(gpuDisplay());m_client->setCompositionPrecisionAvailable(m_compositionCounters->preciseTransform.load()>0);
        const auto reserved=CompositionNode::reservedPayloadBytes(),budget=CompositionBudget::gpuBytes.load();
        m_client->setTransformPreviewLimits(m_compositionCounters->maxTextureEdge.load(),budget-std::min(budget,reserved));}
    if (m_generation != m_client->generation()) { resetCompositionDevice();stopNavigation();m_displayDocumentSize={};m_pendingDocumentSize={};m_sizeRevision=0;m_overview={};endPicking();cancelSelectionDrag(); m_generation = m_client->generation(); m_fitPending = true; }
    retryCompositionIfPossible();
    const QSize logicalSize(m_client->documentWidth(),m_client->documentHeight());
    if(logicalSize!=m_pendingDocumentSize){m_pendingDocumentSize=logicalSize;m_sizeRevision=m_client->revision();}
    const int view = m_interactive ? 0 : 1;
    m_image = m_client->frame(view); m_imageRegion = m_client->frameRegion(view);
    m_imageRevision=m_client->frameRevision(view);
    if(m_interactive && window())m_client->setCompositionDevice(m_compositionEpoch,CompositionNode::supportsWindow(window()) && !m_compositionFailed && isVisible());
    m_compositionPacket=m_interactive && m_client->gpuCompositionEnabled()?m_client->compositionPacket():CompositionPacketPtr{};
    m_inkBlock=0;
    const auto &ink=m_client->inkPreview();
    if(m_interactive && ink.generation==m_generation && !ink.image.isNull() && ink.revision>=m_imageRevision &&
       (!m_compositionPacket || ink.revision>m_compositionPacket->info.key.revision)){
        m_inkBlock=ink.block;m_image=ink.image;m_imageRevision=ink.revision;
        m_imageRegion=QRectF(0,0,logicalSize.width(),logicalSize.height());
        m_compositionPacket.reset();
    }
    // Keep old pixels and their canvas geometry together until the replacement
    // publication arrives. In particular, rotation must not put a landscape
    // packet over a portrait transparency grid while its sources are preparing.
    const bool sizedPacket=m_compositionPacket &&
        QSize(int(m_compositionPacket->info.document_width),int(m_compositionPacket->info.document_height))==logicalSize &&
        m_compositionPacket->info.key.document_generation==m_generation && m_compositionPacket->info.key.revision>=m_sizeRevision;
    const bool sizedFrame=!m_image.isNull() && m_imageRevision>=m_sizeRevision;
    if(m_displayDocumentSize.isEmpty() || ((sizedPacket || sizedFrame) && m_displayDocumentSize!=logicalSize)){
        m_displayDocumentSize=logicalSize;m_overview={};
        if(!sizedFrame){m_image={};m_imageRegion={};}
        emit viewChanged();
    }

    m_movePreparation=m_client->movePreparation();
    m_moveWarmupPending=m_movePreparation && m_movePreparation->uploads->load()==0;
    const QRectF document(0,0,m_client->documentWidth(),m_client->documentHeight());
    if(m_interactive){
        // Preserve the sharpest full view for this revision while the CPU
        // renderer catches up with rapid changes of viewport and scale.
        auto retain=[&](const QImage &image,quint64 revision){
            if(image.isNull() || (!m_overview.isNull() && (revision<m_overviewRevision ||
               (revision==m_overviewRevision && image.width()<=m_overview.width()))))return;
            m_overview=image;
            m_overviewRevision=revision;
        };
        if(m_client->frameRegion(1)==document)retain(m_client->frame(1),m_client->frameRevision(1));
        if(!m_inkBlock && m_imageRegion==document && !m_client->adjustmentActive() &&
           !m_client->transformActive() && !m_client->layerMoveActive() && !m_client->liquifyActive())
            retain(m_image,m_imageRevision);
    }
    if(m_interactive && m_overview.isNull() && !m_viewTimer.isActive())m_viewTimer.start();
    const bool wasForward=forwardPreview();
    m_residentPreview=m_syncPassive?nullptr:m_client->residentPreview();
    m_residentEditing=m_client->transformActive() || m_client->liquifyActive() || m_client->layerMoveActive();
    auto handoff=m_client->compositionHandoffRevision();
    // GPU-only canvases may never receive a CPU frame to retire the liquify overlay.
    if(m_residentPreview && !m_residentEditing)handoff=std::max(handoff,m_client->revision());
    m_compositionCounters->handoffRevision=m_interactive?handoff:0;
    if(wasForward!=forwardPreview())emit residentPresentationChanged();
    if (m_fitPending) fitToView();
    update();
    if(m_compositionPacket && m_compositionPacket->transform && window())window()->update();
}
void CanvasItem::requestView() {
    if(m_previewPart)return;
    if (m_syncPassive && m_client && (!isVisible() || !window())) {
        m_client->setSyncOutputSize(this,{});
        return;
    }
    if (!m_client || !m_client->ready() || !window() || width() < 1 || height() < 1) return;
    if(m_interactive)m_client->setResidentGpuPreviewAvailable(gpuDisplay());
    const QRectF document(0, 0, m_client->documentWidth(), m_client->documentHeight());
    const QRectF region = m_interactive ? prefetchedDocumentRect() : document;
    const qreal dpr = window()->devicePixelRatio();
    const QSize pixels(qCeil(region.width() * m_zoom * dpr), qCeil(region.height() * m_zoom * dpr));
    if (m_syncPassive) {
        const QSize full(m_client->documentWidth(),m_client->documentHeight());
        const QSize display(qCeil(width()*dpr),qCeil(height()*dpr));
        m_client->setSyncOutputSize(this,full.boundedTo(full.scaled(display,Qt::KeepAspectRatioByExpanding)));
        return;
    }
    m_client->requestViewport(m_interactive ? 0 : 1, region, pixels, !region.isEmpty());
    if(m_interactive)m_client->setCompositionDevice(m_compositionEpoch,CompositionNode::supportsWindow(window()) && !m_compositionFailed && isVisible());
    if(m_interactive)m_client->ensureOverview();
}
bool CanvasItem::gpuDisplay() const {
    const auto api=window()?window()->rendererInterface()->graphicsApi():QSGRendererInterface::Unknown;
    return m_client && m_client->gpuAccelerationEnabled() && api!=QSGRendererInterface::Software && api!=QSGRendererInterface::Unknown && api!=QSGRendererInterface::Null;
}
QVariantMap CanvasItem::compositionStatistics()const{
    const auto &c=*m_compositionCounters;
    return {{"currentEpoch",m_compositionEpoch},{"retries",m_compositionRetries},{"failed",m_compositionFailed},{"adjustmentUpdates",c.adjustmentUpdates.load()},{"uploads",c.uploads.load()},{"uploadBytes",c.uploadBytes.load()},{"passes",c.passes.load()},
        {"replayTiles",c.replayTiles.load()},{"continuedTiles",c.continuedTiles.load()},{"replayDabs",c.replayDabs.load()},{"planeTiles",c.planeTiles.load()},{"coatContinued",c.coatContinued.load()},{"materialTiles",c.materialTiles.load()},
        {"nativeInkUploads",c.nativeInkUploads.load()},{"nativeInkImports",c.nativeInkImports.load()},{"nativeInkReuses",c.nativeInkReuses.load()},
        {"pressureTiles",c.pressureTiles.load()},{"pressureContinued",c.pressureContinued.load()},
        {"adoptions",c.adoptions.load()},{"revision",c.revision.load()},{"epoch",c.epoch.load()},
        {"request",c.request.load()},{"textureBytes",c.textureBytes.load()},{"failures",c.failures.load()},
        {"processReservedPayloadBytes",CompositionNode::reservedPayloadBytes()},
        {"lastUploadNs",c.lastUploadNs.load()},{"lastSubmitNs",c.lastSubmitNs.load()},{"lastSubmitGeometry",c.lastSubmitGeometry.load()},
        {"nodeRevision",c.nodeRevision.load()},{"nodeRequest",c.nodeRequest.load()},
        {"nodeGeometry",c.nodeGeometry.load()},{"nodeEpoch",c.nodeEpoch.load()},
        {"testReadbacks",c.testReadbacks.load()},{"preciseTransform",c.preciseTransform.load()},{"maxTextureEdge",c.maxTextureEdge.load()},{"pipelineCreates",c.pipelineCreates.load()},
        {"geometryReuses",c.geometryReuses.load()},{"pageTableCreates",c.pageTableCreates.load()},{"axisCreates",c.axisCreates.load()},
        {"parameterBufferCreates",c.parameterBufferCreates.load()},{"bindingCreates",c.bindingCreates.load()},
        {"composedPixels",c.composedPixels.load()},{"lastDirtyArea",c.lastDirtyArea.load()},{"displayPixels",c.displayPixels.load()},{"lastDisplayArea",c.lastDisplayArea.load()},
        {"fallback",!m_compositionFailureReason.isEmpty()?m_compositionFailureReason:(m_client && !m_client->gpuAccelerationEnabled())?QStringLiteral("CPU: disabled by compute hardware setting"):!compositionDisplayRequested()?QStringLiteral("CPU: composition disabled"):!CompositionNode::supportsWindow(window())?QStringLiteral("CPU: composition requires Qt 6.6+ D3D11"):m_client?m_client->compositionFallback():QString()}};
}
QRectF CanvasItem::prefetchedDocumentRect() const {
    if(!m_client || width()<=0 || height()<=0)return {};
    const qreal dpr=window()?window()->devicePixelRatio():1.;
    const QRectF document(0,0,m_client->documentWidth(),m_client->documentHeight());
    const QRectF visible=QRectF(documentPoint({0,0}),QSizeF(width()/m_zoom,height()/m_zoom)).intersected(document);
    const qreal margin=128/m_zoom;
    const auto ahead=m_velocity*.12/m_zoom;
    QRectF region=visible.adjusted(-margin-std::max(0.,ahead.x()),-margin-std::max(0.,ahead.y()),
                                  margin-std::min(0.,ahead.x()),margin-std::min(0.,ahead.y())).intersected(document);
    const double density=m_zoom*dpr;
    if(region.width()*region.height()*density*density>CompositionBudget::cpuViewPixels() || region.width()*density>8192 || region.height()*density>8192)
        return visible;
    return region;
}
QRectF CanvasItem::documentRect() const {
    if (!m_client) return {};
    const auto dimensions=m_displayDocumentSize.isEmpty()?QSize(m_client->documentWidth(),m_client->documentHeight()):m_displayDocumentSize;
    const QSizeF size(dimensions.width()*m_zoom,dimensions.height()*m_zoom);
    return {QPointF((width() - size.width()) / 2, (height() - size.height()) / 2) + m_pan, size};
}
QPointF CanvasItem::documentPoint(QPointF local) const { return (local - documentRect().topLeft()) / m_zoom; }
QRectF CanvasItem::visibleDocumentRect() const {
    if(!m_client || width()<=0 || height()<=0 || m_zoom<=0)return {};
    return QRectF(documentPoint({0,0}),QSizeF(width()/m_zoom,height()/m_zoom)).intersected(QRectF(0,0,m_client->documentWidth(),m_client->documentHeight()));
}
void CanvasItem::fitToView() {
    if (!m_client || width() < 1 || height() < 1) return;
    stopNavigation();
    const qreal margin = m_interactive ? 64 : 8;
    m_zoom = std::clamp(std::min((width() - margin) / m_client->documentWidth(), (height() - margin) / m_client->documentHeight()), .00001, maximumCanvasZoom);
    if(m_fitPending) m_zoom*=m_initialFitRatio;
    m_pan = {}; m_fitPending = false; emit viewChanged(); update();
}
void CanvasItem::setInitialFitRatio(qreal ratio) {
    if(std::isfinite(ratio)) m_initialFitRatio=std::clamp(ratio,qreal(.1),qreal(1));
}
void CanvasItem::actualSize() { stopNavigation();m_zoom = 1; m_pan = {}; emit viewChanged(); update(); }
void CanvasItem::panBy(qreal dx,qreal dy) { if(!std::isfinite(dx) || !std::isfinite(dy))return;stopNavigation();m_pan+=QPointF(dx,dy);emit viewChanged();update(); }
void CanvasItem::zoomBy(qreal factor) {zoomAround(factor,{width()/2,height()/2});}
void CanvasItem::zoomAround(qreal factor,QPointF position) {
    if(!m_interactive || !m_client || !std::isfinite(factor) || factor<=0 || width()<=0 || height()<=0)return;
    const auto target=std::clamp((m_zoomAnimating?m_zoomTarget:m_zoom)*factor,.00001,maximumCanvasZoom);
    m_velocity={};m_zoomFrom=m_zoom;m_zoomTarget=target;m_zoomAnchor=position;m_zoomDocument=documentPoint(position);
    m_zoomStarted=m_navigationClock.elapsed();m_navigationLast=m_zoomStarted;m_zoomAnimating=true;m_navigationTimer.start();
}
void CanvasItem::stopNavigation() {
    m_navigationTimer.stop();m_zoomAnimating=false;m_velocity={};
}
void CanvasItem::animateNavigation() {
    if(!isVisible() || (!isEnabled() && !m_resizeNavigation) || !m_client){stopNavigation();return;}
    const auto now=m_navigationClock.elapsed();
    const auto dt=std::clamp((now-m_navigationLast)/1000.,0.,.032);m_navigationLast=now;
    if(m_zoomAnimating){
        const auto t=std::clamp((now-m_zoomStarted)/140.,0.,1.);
        const auto blend=1-std::pow(1-t,3);
        m_zoom=std::exp(std::log(m_zoomFrom)+(std::log(m_zoomTarget)-std::log(m_zoomFrom))*blend);
        if(t>=1){m_zoom=m_zoomTarget;m_zoomAnimating=false;}
        m_pan+=m_zoomAnchor-(documentRect().topLeft()+m_zoomDocument*m_zoom);
    }else{
        const auto damping=std::exp(-8.*dt);
        m_pan+=m_velocity*((1-damping)/8.);m_velocity*=damping;
        if(QLineF({},m_velocity).length()<8 || now-m_inertiaStarted>1000)m_velocity={};
    }
    if(!m_zoomAnimating && m_velocity.isNull())m_navigationTimer.stop();
    emit viewChanged();update();
}
void CanvasItem::beginPan(QPointF position) {
    stopNavigation();m_last=position;m_panning=true;m_panClock.restart();refreshBrushCursor();
}
void CanvasItem::movePan(QPointF position) {
    const auto delta=position-m_last;
    const auto dt=std::max(.004,m_panClock.restart()/1000.);
    const auto speed=delta/dt;const auto length=QLineF({},speed).length();
    m_velocity=length>3000?speed*(3000/length):speed;
    m_pan+=delta;m_last=position;emit viewChanged();update();
}
void CanvasItem::endPan() {
    m_panning=false;
    if(m_panClock.isValid() && m_panClock.elapsed()<80 && QLineF({},m_velocity).length()>40){
        m_inertiaStarted=m_navigationLast=m_navigationClock.elapsed();m_navigationTimer.start();
    }else m_velocity={};
    refreshBrushCursor();
}
void CanvasItem::geometryChange(const QRectF &geometry, const QRectF &old) {
    QQuickItem::geometryChange(geometry, old);
    if ((!m_interactive && !m_syncPassive) || m_fitPending) fitToView();
    else if(m_layoutCaptured) m_pan+=QPointF((old.width()-geometry.width())/2,(old.height()-geometry.height())/2);
    emit viewChanged(); update();
}
void CanvasItem::captureLayoutPosition() {
    if(m_layoutCaptured || !m_interactive || m_fitPending || !m_client || !window())return;
    m_layoutCaptured=true;m_layoutOrigin=mapToScene(documentRect().topLeft());m_layoutWindow=window();m_layoutGeneration=m_client->generation();
    m_layoutGeometry={mapToScene({0,0}),size()};
}
void CanvasItem::restoreLayoutPosition() {
    if(!m_layoutCaptured)return;
    m_layoutCaptured=false;
    if(window()!=m_layoutWindow || !m_client || m_client->generation()!=m_layoutGeneration || m_fitPending)return;
    // Repeated layout publication can leave the actual canvas unchanged.
    // It must not cancel an in-flight zoom or restore its earlier pan.
    if(m_layoutGeometry==QRectF(mapToScene({0,0}),size()))return;
    stopNavigation();
    m_pan+=m_layoutOrigin-mapToScene(documentRect().topLeft());emit viewChanged();update();
}
QSGNode *CanvasItem::updatePaintNode(QSGNode *old, UpdatePaintNodeData *) {
    if(gpuDisplay() && !m_compositionCounters->maxTextureEdge.load())
        m_compositionCounters->maxTextureEdge=CompositionNode::textureLimit(window());
    CanvasPresentationIdentity adopted;
    // Early/error returns publish invalid. Read only the item's synchronized
    // snapshot, never PaintCoreClient's live GUI metadata in this observer.
    const auto observation=qScopeGuard([&]{if(m_presentationObserver)m_presentationObserver->adopted(adopted);});
    auto *node = static_cast<CanvasNode *>(old);
    if ((!m_residentPreview && !m_movePreparation && !m_compositionPacket && m_image.isNull() && m_overview.isNull()) || !window()) { delete node; return nullptr; }
    if(!node)node=new CanvasNode;
    if(node->generation!=m_generation){node->generation=m_generation;node->displayedRevision=0;}
    const bool finalResidentPacket=m_residentPreview && !m_residentEditing && m_compositionPacket &&
        (!m_compositionPacket->preview || m_compositionPacket->adjustment) &&
        m_compositionPacket->info.key.revision>=m_residentPreview->revision;
    const bool useComposition=m_interactive && !m_previewPart && (!m_residentPreview || finalResidentPacket) && m_compositionPacket &&
        !m_compositionFailed && m_compositionPacket->info.key.device_epoch==m_compositionEpoch &&
        m_compositionPacket->info.key.document_generation==m_generation &&
        (node->composition || m_compositionPacket->preview || m_compositionPacket->info.key.revision>=node->displayedRevision);
    if(useComposition){
        if(node->composition && node->compositionEpoch!=m_compositionEpoch){delete node->composition;node->composition=nullptr;}
        if(!node->composition){
            QPointer<CanvasItem> self=this;
            node->composition=CompositionNode::create(window(),m_compositionPacket,m_compositionCounters,[self](QString reason,CompositionPacketPtr packet){
                if(self)QMetaObject::invokeMethod(self,[self,reason,packet=std::move(packet)]{
                    if(self)self->compositionFallback(reason,packet);
                },Qt::QueuedConnection);
            },[self](CompositionPacketPtr packet){
                if(!self)return;
                const auto key=packet->info.key;
                QMetaObject::invokeMethod(self,[self,key]{
                    if(self && self->m_client && self->m_interactive && !self->m_previewPart && self->m_compositionEpoch==key.device_epoch){
                        const auto budget=CompositionBudget::gpuBytes.load(),reserved=CompositionNode::reservedPayloadBytes();
                        self->m_client->setTransformPreviewLimits(self->m_compositionCounters->maxTextureEdge.load(),budget-std::min(budget,reserved));
                        self->m_client->compositionPrimaryAdopted(key.document_generation,key.device_epoch,key.revision);
                    }
                },Qt::QueuedConnection);
            });
            if(node->composition){node->compositionEpoch=m_compositionEpoch;node->appendChildNode(node->composition);}
        }else if(!node->composition->sync(m_compositionPacket)){
            delete node->composition;node->composition=nullptr;
        }
        if(node->composition){
            const auto &r=m_compositionPacket->region;
            const bool present=node->composition->ready() && (m_compositionPacket->preview || m_compositionPacket->info.key.revision>=node->displayedRevision);
            node->composition->setRect(present?QRectF(documentRect().topLeft()+r.topLeft()*m_zoom,r.size()*m_zoom):QRectF());
            if(present){
                node->displayedRevision=m_compositionPacket->info.key.revision;
                m_compositionCounters->nodeEpoch=m_compositionPacket->info.key.device_epoch;
                m_compositionCounters->nodeRevision=m_compositionPacket->info.key.revision;
                m_compositionCounters->nodeRequest=m_compositionPacket->info.key.request_id;
                m_compositionCounters->nodeGeometry=m_compositionPacket->geometrySequence;
                if(node->image)node->image->setRect({});for(auto *tile:node->overview)if(tile)tile->setRect({});
                if(node->preview){delete node->preview;node->preview=nullptr;}
                if(m_presentationObserver){
                    const auto &key=m_compositionPacket->info.key;
                    adopted={quintptr(this),quintptr(window()),m_generation,0,key.revision,0,r,documentRect(),size(),m_zoom,false,true};
                    adopted.deviceEpoch=key.device_epoch;adopted.request=key.request_id;adopted.publication=key.publication;
                    adopted.plan=key.lease_id;adopted.composition=true;
                    adopted.geometryKey=m_compositionPacket->geometrySequence;adopted.presentationDelta=m_compositionPacket->presentationDelta;
                    adopted.source=m_compositionPacket->editSequence;
                    if(m_compositionPacket->transform)adopted.firstVertex={m_compositionPacket->transform->geometry.points[0],m_compositionPacket->transform->geometry.points[1]};
                }
                return node;
            }
        }
    }else if(node->composition && m_inkBlock && node->compositionEpoch==m_compositionEpoch){
        node->composition->setRect({});
    }else if(node->composition){delete node->composition;node->composition=nullptr;node->compositionEpoch=0;}
    if(m_previewPart){
        if(!m_residentPreview){delete node;return nullptr;}
        const qreal density=m_presentationRect.width()/std::max(1,m_residentPreview->documentSize.width())*window()->effectiveDevicePixelRatio();
        auto current=ResidentPreviewTextures::acquire(window(),*m_residentPreview,m_residentPreview.get(),density);
        auto prepared=m_residentPreview->prepared?ResidentPreviewTextures::acquire(window(),*m_residentPreview->prepared,m_residentPreview.get(),density):nullptr;
        if(!current || (m_residentPreview->prepared && !prepared)){delete node;return nullptr;}
        if(node->image && node->image->ownsTexture()){delete node->image;node->image=nullptr;}
        node->sources={std::move(current),std::move(prepared)};
        if(!node->image){node->image=new QSGSimpleTextureNode;node->appendChildNode(node->image);}
        node->image->setTexture(node->sources[0]->images[size_t(m_previewPart)]);node->image->setFiltering(QSGTexture::Linear);
        // The background providers share resident textures with the mesh shader.
        // Each selected mip is its own cached texture; providers and mesh use
        // that same level without generating another GPU mip pyramid.
        const auto mipmap=QSGTexture::None;
        static_cast<QSGOpaqueTextureMaterial*>(node->image->material())->setMipmapFiltering(mipmap);
        if(auto *opaque=node->image->opaqueMaterial())static_cast<QSGOpaqueTextureMaterial*>(opaque)->setMipmapFiltering(mipmap);
        node->image->markDirty(QSGNode::DirtyMaterial);
        node->image->setRect(m_presentationRect);return node;
    }
    if(node->sources[0]){delete node->image;node->image=nullptr;node->imageKey=0;node->sources={};}
    const bool warmMove=!m_residentPreview && m_movePreparation && m_previewPart==0;
    if(warmMove){
        if(!node->preparedSource || node->preparedSource->sourceId!=m_movePreparation->sourceId)
            node->preparedSource=ResidentPreviewTextures::acquire(window(),*m_movePreparation);
        if(node->preparedSource && m_movePreparation->uploads->load()==0){
            if(!node->moveWarmup){
                node->moveWarmup=new LiquifyPreviewNode;
                if(node->image)node->insertChildNodeBefore(node->moveWarmup,node->image);
                else node->appendChildNode(node->moveWarmup);
            }
            ResidentPreviewFrame frame;
            static_cast<ResidentPreviewAssets&>(frame)=*m_movePreparation;
            const auto document=documentRect();
            frame.documentSize=QSize(m_client?m_client->documentWidth():int(document.width()),
                m_client?m_client->documentHeight():int(document.height()));
            frame.columns=2;frame.rows=2;
            const float w=float(frame.documentSize.width()),h=float(frame.documentSize.height());
            frame.vertices={{0,0,0,0},{w,0,1,0},{0,h,0,1},{w,h,1,1}};
            if(!node->moveWarmup->sync(window(),frame,document)){delete node;return nullptr;}
        }else if(node->moveWarmup){
            delete node->moveWarmup;node->moveWarmup=nullptr;
        }
    }else{
        if(node->moveWarmup){delete node->moveWarmup;node->moveWarmup=nullptr;}
        if(!m_movePreparation)node->preparedSource.reset();
    }
    if(m_residentPreview){
        for(auto *tile:node->overview)if(tile)tile->setRect({});
        if(node->image){delete node->image;node->image=nullptr;node->imageKey=0;}
        if(!node->preview){node->preview=new LiquifyPreviewNode;node->appendChildNode(node->preview);}
        if(!node->preview->sync(window(),*m_residentPreview,documentRect())){qWarning("Unable to allocate resident preview textures");delete node;return nullptr;}
        if(m_presentationObserver)adopted={quintptr(this),quintptr(window()),m_generation,m_residentPreview->sourceId,
            m_residentPreview->revision,0,{},documentRect(),size(),m_zoom,true,true,m_residentPreview->presentationDelta};
        if(m_presentationObserver && !m_residentPreview->vertices.isEmpty()){
            const auto &vertices=m_residentPreview->vertices;
            adopted.geometryKey=quint64(qHashBits(vertices.constData(),size_t(vertices.size())*sizeof(vertices[0])));
            adopted.firstVertex={vertices[0][0],vertices[0][1]};
        }
        return node;
    }
    if(node->preview){delete node->preview;node->preview=nullptr;}
    if(node->overviewKey!=m_overview.cacheKey()){
        for(auto *&tile:node->overview){delete tile;tile=nullptr;}
        delete node->overviewTexture;node->overviewTexture=nullptr;
        if(!m_overview.isNull())node->overviewTexture=window()->createTextureFromImage(m_overview);
        node->overviewKey=m_overview.cacheKey();
    }
    if(node->overviewTexture){
        const auto dimensions=m_displayDocumentSize.isEmpty()?QSize(m_client->documentWidth(),m_client->documentHeight()):m_displayDocumentSize;
        const QRectF document{QPointF(),QSizeF(dimensions)};
        const auto cut=m_image.isNull()?QRectF():m_imageRegion.intersected(document);
        std::array<QRectF,4> regions{document,QRectF(),QRectF(),QRectF()};
        if(!cut.isEmpty())regions={QRectF(0,0,document.width(),cut.top()),
            QRectF(0,cut.bottom(),document.width(),document.height()-cut.bottom()),
            QRectF(0,cut.top(),cut.left(),cut.height()),
            QRectF(cut.right(),cut.top(),document.width()-cut.right(),cut.height())};
        for(size_t i=0;i<regions.size();++i){
            auto *&tile=node->overview[i];
            if(!tile){tile=new QSGSimpleTextureNode;tile->setTexture(node->overviewTexture);tile->setFiltering(QSGTexture::Linear);node->prependChildNode(tile);}
            tile->setTexture(node->overviewTexture);
            const auto &r=regions[i];tile->setRect(QRectF(documentRect().topLeft()+r.topLeft()*m_zoom,r.size()*m_zoom));
            tile->setSourceRect(QRectF(r.x()/document.width()*m_overview.width(),r.y()/document.height()*m_overview.height(),r.width()/document.width()*m_overview.width(),r.height()/document.height()*m_overview.height()));
        }
    }else for(auto *tile:node->overview)if(tile)tile->setRect({});
    if(m_image.isNull()){if(node->image){delete node->image;node->image=nullptr;node->imageKey=0;}return node;}
    if(!node->image){
        auto *texture=window()->createTextureFromImage(m_image);if(!texture){delete node;return nullptr;}
        node->image=new QSGSimpleTextureNode;node->image->setTexture(texture);node->imageKey=m_image.cacheKey();
        node->image->setOwnsTexture(true);node->appendChildNode(node->image);
    }
    node->image->setFiltering(QSGTexture::Nearest);
    // The scene graph owns GPU resources; no graphics objects cross the GUI/worker boundary.
    if (node->imageKey != m_image.cacheKey()) {
        InteractionTrace::Scope trace("move.render.replaceFrameTexture");
        if(trace.active)trace.event.value=double(m_image.cacheKey());
        QSGTexture *texture = window()->createTextureFromImage(m_image);
        if (!texture) { delete node; return nullptr; }
        // setTexture deletes the previous texture when ownsTexture is true.
        node->image->setTexture(texture); node->imageKey = m_image.cacheKey();
    }
    node->image->setSourceRect(m_inkBlock ? QRectF(QPointF(),m_imageRegion.size()/m_inkBlock)
                                         : QRectF(QPointF(),m_image.size()));
    // A viewport frame covers only its document-space region, never the whole canvas.
    node->image->setRect(QRectF(documentRect().topLeft() + m_imageRegion.topLeft() * m_zoom,
                                 m_imageRegion.size() * m_zoom));
    if(m_presentationObserver)adopted={quintptr(this),quintptr(window()),m_generation,0,m_imageRevision,node->imageKey,
        m_imageRegion,documentRect(),size(),m_zoom,false,true};
    node->displayedRevision=std::max(node->displayedRevision,m_imageRevision);
    if(m_interactive && !m_previewPart && m_compositionCounters->handoffRevision.load() &&
       m_imageRevision>=m_compositionCounters->handoffRevision.load()){
        QPointer<CanvasItem> self=this;const auto generation=m_generation,epoch=m_compositionEpoch,revision=m_imageRevision;
        QMetaObject::invokeMethod(this,[self,generation,epoch,revision]{
            if(self && self->m_client && self->m_compositionEpoch==epoch)self->m_client->compositionPrimaryAdopted(generation,epoch,revision);
        },Qt::QueuedConnection);
    }
    return node;
}
InputSample CanvasItem::mouseSample(QPointF local, Qt::MouseButtons buttons) {
    InputSample s; s.position = documentPoint(local); s.buttons = static_cast<quint32>(buttons);
    s.capabilities = 16; s.timestamp = static_cast<quint64>(m_clock.nsecsElapsed()); return s;
}
bool CanvasItem::beginLayerMove(QPointF local, bool pick) {
    if(!m_client || !m_client->beginLayerMove(documentPoint(local),pick && m_client->moveAutoSelect()))return false;
    m_moveStart=documentPoint(local);m_moveGeneration=m_client->generation();
    m_pickMoving=pick;m_moving=true;return true;
}
void CanvasItem::updateLayerMove(QPointF local) {
    if(!m_moving || !m_client || m_client->generation()!=m_moveGeneration)return;
    const auto delta=documentPoint(local)-m_moveStart;
    if(std::isfinite(delta.x()) && std::isfinite(delta.y()) && std::abs(delta.x())<=1000000 && std::abs(delta.y())<=1000000)
        m_client->updateLayerMove(QPoint(qRound(delta.x()),qRound(delta.y())));
}
void CanvasItem::finishLayerMove(QPointF local) {
    if(!m_moving)return;
    updateLayerMove(local);m_moving=false;
    if(!m_client || m_client->generation()!=m_moveGeneration)return;
    const auto delta=documentPoint(local)-m_moveStart;
    const bool valid=std::isfinite(delta.x()) && std::isfinite(delta.y()) && std::abs(delta.x())<=1000000 && std::abs(delta.y())<=1000000;
    m_client->finishLayerMove(valid?QPoint(qRound(delta.x()),qRound(delta.y())):QPoint{},valid);
}
void CanvasItem::cancelLayerMove(const char *reason) {
    if(m_moving && InteractionTrace::enabled.load(std::memory_order_relaxed)){
        InteractionTrace::Scope trace("move.cancel.context");
        InteractionTrace::point(reason,1);
        InteractionTrace::point("move.cancel.canvas",double(quintptr(this)));
        InteractionTrace::point("move.cancel.window",double(quintptr(m_observedWindow.data())));
        InteractionTrace::point("move.cancel.client",double(quintptr(m_client)));
        InteractionTrace::point("move.cancel.device",m_penDevice?double(m_penDevice->systemId()):0);
        InteractionTrace::point("move.cancel.generation",m_client?double(m_client->generation()):0);
        InteractionTrace::point("move.cancel.sequence",m_client?double(m_client->moveSequence()):0);
    }
    if(m_moving && m_client && m_client->generation()==m_moveGeneration)m_client->finishLayerMove({},false);
    m_moving=false;
}
bool CanvasItem::beginSelection(QPointF local,Qt::KeyboardModifiers modifiers) {
    if(!m_client || !m_client->ready() || m_client->drawing() || m_client->layerEditBusy() || m_client->fileBusy()) return false;
    if(m_selecting && m_selectionKind==3) {
        const auto point=documentPoint(local);
        if(m_selectionPoints.size()>=3 && QLineF(point,m_selectionPoints.first()).length()*m_zoom<=6)finishPolygon();
        else {appendSelectionPoint(point);m_selectionEnd=point;emit selectionDragChanged();}
        return true;
    }
    m_selectionStart=m_selectionEnd=documentPoint(local);m_selectionGeneration=m_client->generation();
    m_selectionPoints.clear();
    m_selectionKind=m_client->selectionTool()-1;
    // Shift adds to the selection; the square/circle constraint comes from Shift during the drag,
    // matching the usual "hold Shift while dragging" gesture but never blocking additive selection.
    const bool add=modifiers.testFlag(Qt::ShiftModifier),subtract=modifiers.testFlag(Qt::AltModifier);
    m_selectionOperation=add ? (subtract ? 3 : 1) : (subtract ? 2 : m_client->selectionOperation());
    m_selectionConstrained=false;
    if(m_selectionKind>=2)appendSelectionPoint(m_selectionStart);
    m_selecting=true;emit selectionDragChanged();return true;
}
void CanvasItem::updateSelection(QPointF local,Qt::KeyboardModifiers modifiers) {
    if(!m_selecting || !m_client) return;
    const auto point=documentPoint(local);
    m_selectionEnd={std::clamp(point.x(),qreal(0),qreal(m_client->documentWidth())),std::clamp(point.y(),qreal(0),qreal(m_client->documentHeight()))};
    if(m_selectionKind==2)appendSelectionPoint(m_selectionEnd);
    const bool constrained=m_selectionKind<2 && modifiers.testFlag(Qt::ShiftModifier);
    if(constrained!=m_selectionConstrained){m_selectionConstrained=constrained;emit selectionDragChanged();}
    else emit selectionDragChanged();
}
QRectF CanvasItem::constrainedRect(QPointF anchor,QPointF corner) {    // Square/circle: the pressed corner stays put and the box grows along the drag direction until
    // both sides match, so the shape follows the pointer instead of drifting.
    const qreal side=qMax(qAbs(corner.x()-anchor.x()),qAbs(corner.y()-anchor.y()));
    const qreal x=corner.x()>=anchor.x()?anchor.x():anchor.x()-side;
    const qreal y=corner.y()>=anchor.y()?anchor.y():anchor.y()-side;
    return QRectF(x,y,side,side);
}
QRectF CanvasItem::selectionPreviewRect() const {    auto rect=QRectF(m_selectionStart,m_selectionEnd).normalized();
    if(!m_selectionConstrained)return rect;
    return constrainedRect(m_selectionStart,m_selectionEnd);
}

QColor CanvasItem::pickColorAt(QPointF local) const {
    if(!m_client) return {};
    // The ABI maps document coordinates into the current composited viewport frame.
    // Read-only: no history entry, no revision change.
    const auto document = documentPoint(local);
    if(document.x() < 0 || document.y() < 0 || document.x() >= m_client->documentWidth() || document.y() >= m_client->documentHeight()) return {};
    return m_client->samplePickingPixel(document.x(), document.y());
}void CanvasItem::finishSelection(QPointF local,Qt::KeyboardModifiers modifiers) {
    if(!m_selecting) return;
    // Keep the shift constraint rather than resetting the modifiers: the release position decides
    // the committed square/circle together with the anchor.
    updateSelection(local,modifiers);
    if(m_selectionKind==3)return;
    if(m_selectionKind==2) {
        const auto points=m_selectionPoints;cancelSelectionDrag();
        if(m_client && m_client->generation()==m_selectionGeneration && points.size()>=3)m_client->editSelectionPath(points,m_selectionOperation,false);
        return;
    }
    const auto rect=selectionPreview();cancelSelectionDrag();
    if(m_client && m_client->generation()==m_selectionGeneration && rect.width()>=1 && rect.height()>=1) m_client->editSelection(rect,m_selectionKind,m_selectionOperation);
}
void CanvasItem::appendSelectionPoint(QPointF point) {
    if(m_selectionPoints.size()>4096)return;
    if(m_selectionPoints.isEmpty() || QLineF(point,m_selectionPoints.last()).length()*m_zoom>=1)m_selectionPoints.append(point);
}
QVariantList CanvasItem::selectionPreviewPoints() const {
    QVariantList points;if(!m_selecting || m_selectionKind<2)return points;
    for(const auto &point:m_selectionPoints)points.append(point);
    if(m_selectionKind==3)points.append(m_selectionEnd);
    return points;
}
void CanvasItem::finishPolygon() {
    if(!m_selecting || m_selectionKind!=3)return;
    const auto points=m_selectionPoints;cancelSelectionDrag();
    if(m_client && m_client->generation()==m_selectionGeneration && points.size()>=3)m_client->editSelectionPath(points,m_selectionOperation,true);
}
void CanvasItem::cancelSelectionDrag(){if(m_selecting){m_selecting=false;m_selectionPoints.clear();emit selectionDragChanged();}}
bool CanvasItem::beginGuided(InputSample sample, bool ctrl) {
    m_snapping = ctrl && m_snapEnabled && !m_client->liquifyActive();
    if (m_snapping) emit guideBegin(sample.position);
    m_recordShape=false;
    m_previewShape=false;
    if(!m_client->beginStroke(sample))return false;
    if(m_shapeAssist && !m_snapping && !m_client->liquifyActive()){
        m_recordShape=true;m_shapeSample=sample;
        emit shapeStart(sample.position);
    }
    return true;
}
void CanvasItem::acceptShapePreview(){
    if(!m_client || !m_stroke || !m_recordShape || !m_client->drawing())return;
    m_previewShape=true;
    m_client->cancelStroke();
}
bool CanvasItem::paintShape(const QVariantList &path){
    return m_client && m_client->commitShape(m_shapeSample,path);
}

void CanvasItem::moveGuided(InputSample sample) {
    if(m_recordShape){
        if(!m_previewShape && sample.pressure>m_shapeSample.pressure)m_shapeSample.pressure=sample.pressure;
        const auto mods=shortcutModifiersFromSystem();
        emit shapeMove(sample.position,mods.testFlag(Qt::ShiftModifier),mods.testFlag(Qt::ControlModifier));
        if(m_previewShape)return;
    }
    if (m_snapping) {
        m_projected = sample.position;
        emit guideMove(sample.position);
        sample.position = m_projected;
    }
    m_client->strokeTo(sample);
}

void CanvasItem::finishGuided() {
    if(m_recordShape)emit shapeEnd();
    m_recordShape=m_previewShape=false;
    if (m_client->drawing()) m_client->endStroke();
    m_snapping = false;
}

#ifdef Q_OS_WIN
void CanvasItem::drainMouse(bool finish){
    if(!m_rawId)return;
    auto batch=RawMouseQueue::instance().take(m_rawId,finish);
    if(finish || batch.lost)m_rawId=0;
    if(!m_client || !m_client->drawing() || !window() || m_tablet || !m_stroke){
        m_rawId=0;return;
    }
    m_rawReports+=batch.reports;
    if(batch.points.empty())return;
    batch.simplify();
    POINT origin{};
    if(!ClientToScreen(reinterpret_cast<HWND>(window()->winId()),&origin)){m_rawId=0;return;}
    for(const auto &pt:batch.points){
        const auto local=mapFromScene(QPointF(pt.x()-origin.x,pt.y()-origin.y)/window()->devicePixelRatio());
        moveGuided(mouseSample(local,Qt::LeftButton));
        ++m_rawPoints;
    }
}
#endif
void CanvasItem::mousePressEvent(QMouseEvent *e) {
    if (!m_interactive || !m_client || e->source() != Qt::MouseEventNotSynthesized) { e->ignore(); return; }
    syncShortcutModifiers(e->modifiers()|shortcutModifiersFromSystem(),false);
    stopNavigation();
    forceActiveFocus(); m_last = e->position();
    m_cursorInside=contains(e->position());m_cursorPosition=e->position();setCursorSample(mouseSample(e->position(),e->buttons()),e->pointingDevice(),e->type()==QEvent::MouseButtonPress);refreshBrushCursor();
    const bool filterPan=(m_client->adjustmentActive() || m_client->liquifyActive()) && spaceDown();
    if (e->button() == Qt::MiddleButton || spacePanning() || filterPan) { beginPan(e->position());e->accept(); return; }
    if(m_client->liquifyActive()) {
        if(e->button()==Qt::LeftButton) {m_stroke=m_client->beginStroke(mouseSample(e->position(),e->buttons()));if(m_stroke)m_liquifyTimer.start();}
        e->accept();return;
    }
    if(e->button()==Qt::LeftButton && !m_snapEnabled && e->modifiers().testFlag(Qt::ControlModifier) && !m_client->transformActive() && documentRect().contains(e->position())) {
        e->setAccepted(beginLayerMove(e->position(),true));return;
    }
    // Alt is the eyedropper: sample the rendered frame and adopt the colour as the foreground.
    // Nothing is written to the document, so this never creates history.
    if (e->button() == Qt::LeftButton && (e->modifiers().testFlag(Qt::AltModifier) || m_client->eyedropperTool()) && !m_client->selectionTool() && !m_client->moveTool()) {
        if(e->modifiers().testFlag(Qt::AltModifier))setAltHeld(true);
        beginPicking(e->position());
        e->accept(); return;
    }
    if(e->button()!=Qt::LeftButton){e->ignore();return;}
    if(m_client->selectionTool()==5 && documentRect().contains(e->position())) {const bool add=e->modifiers().testFlag(Qt::ShiftModifier),sub=e->modifiers().testFlag(Qt::AltModifier);e->setAccepted(m_client->selectWand(documentPoint(e->position()),add?(sub?3:1):(sub?2:m_client->wandOperation())));return;}
    if(m_client->bucketTool() && documentRect().contains(e->position())) {e->setAccepted(m_client->bucketFill(documentPoint(e->position())));return;}
    if(m_client->selectionTool() && documentRect().contains(e->position())) {e->setAccepted(beginSelection(e->position(),e->modifiers()));return;}
    if (m_client->moveTool() && documentRect().contains(e->position())) { e->setAccepted(beginLayerMove(e->position())); return; }
    if (!m_client->selectionTool() && !m_client->bucketTool() && !m_client->moveTool() && !m_client->transformActive()) {
        if(!m_stroke || !m_client->drawing()) {
            if(m_client->drawing())m_client->endStroke();
            m_stroke=beginGuided(mouseSample(e->position(),e->buttons()),e->modifiers().testFlag(Qt::ControlModifier));
#ifdef Q_OS_WIN
            m_rawId=0;m_rawReports=m_rawPoints=0;
            if(m_stroke && !m_snapping && !m_recordShape && !m_client->liquifyActive() && qEnvironmentVariableIntValue("DV_RAW_MOUSE")==1){
                QPointer<CanvasItem> self=this;
                m_rawId=RawMouseQueue::instance().claim(quint32(e->timestamp()),[self]{if(self)self->drainMouse(false);});
                drainMouse(false);
            }
#endif
        }
    }
    e->setAccepted(m_stroke || m_client->drawing());
}
void CanvasItem::mouseDoubleClickEvent(QMouseEvent *e) {
    if(m_selecting && m_selectionKind==3 && e->button()==Qt::LeftButton){appendSelectionPoint(documentPoint(e->position()));finishPolygon();e->accept();return;}
    QQuickItem::mouseDoubleClickEvent(e);
}
void CanvasItem::mouseMoveEvent(QMouseEvent *e) {
    if(m_tablet){e->accept();return;}
    const auto sample=mouseSample(e->position(),e->buttons());
    m_cursorInside=contains(e->position());
    m_cursorPosition=e->position();
    if(m_client && m_client->drawing() && !m_panning && !m_moving && !m_picking && !m_selecting){
        m_stroke=true;
#ifdef Q_OS_WIN
        if(!m_rawId)
#endif
        moveGuided(sample);
        setCursorSample(sample,e->pointingDevice());
        if(window()){
            // Piggyback on paint frames; avoid a swap request per mouse move.
            if(!m_mousePosePending){m_mousePosePending=true;m_mousePoseDeadline.start();}
        }else refreshBrushCursor();
        e->accept();
        return;
    }
    setCursorSample(sample,e->pointingDevice());
    refreshBrushCursor();
    if (m_panning) { movePan(e->position()); }
    else if(m_moving)updateLayerMove(e->position());
    else if(m_picking && !m_tablet) updatePicking(e->position());
    else if(m_selecting && !m_tablet) updateSelection(e->position(),e->modifiers());
    else if ((m_stroke || m_client->drawing()) && !m_tablet){m_stroke=true;moveGuided(mouseSample(e->position(),e->buttons()));}
    e->accept();
}
void CanvasItem::mouseReleaseEvent(QMouseEvent *e) {
#ifdef Q_OS_WIN
    drainMouse(true);
#endif
    if(!m_tablet){m_cursorPosition=e->position();setCursorSample(mouseSample(e->position(),e->buttons()),e->pointingDevice());}
    if(m_picking && !m_tablet && e->button()==Qt::LeftButton){updatePicking(e->position());endPicking(false);e->accept();return;}
    if(!m_panning && m_selecting && !m_tablet) finishSelection(e->position(),e->modifiers());
    if(m_moving && !m_tablet) finishLayerMove(e->position());
    if ((m_stroke || m_client->drawing()) && !m_tablet) { moveGuided(mouseSample(e->position(), e->buttons())); finishGuided(); m_stroke = false; }
    if(m_panning)endPan();refreshBrushCursor(); e->accept();
}
void CanvasItem::mouseUngrabEvent() {
    if(m_recordShape){m_recordShape=m_previewShape=false;emit shapeAbort();}
#ifdef Q_OS_WIN
    m_rawId=0;
#endif
    cancelLayerMove("move.cancel.Ungrab");
    if(m_panning || m_stroke)stopNavigation();
    endPicking();
    if (m_client && (m_stroke || m_client->drawing())) m_client->cancelStroke();
    m_snapping=false;
    m_stroke = false; m_tablet = false; m_panning = false; m_moving=false;if(m_selectionKind!=3)cancelSelectionDrag();refreshBrushCursor();
    if(tabletContactOwner==this)tabletContactOwner.clear();
}
void CanvasItem::wheelEvent(QWheelEvent *e) {
    if (!m_interactive) { e->ignore(); return; }
    const auto delta=e->pixelDelta().isNull()?e->angleDelta().y()/120.:e->pixelDelta().y()/100.;
    zoomAround(std::pow(1.15,delta),e->position());e->accept();
}
void CanvasItem::keyPressEvent(QKeyEvent *e) {
    if (e->key() == Qt::Key_Space) {setKeySpace(true);applyShortcutCursor(); e->accept(); }
    else if(m_selecting && m_selectionKind==3 && (e->key()==Qt::Key_Return || e->key()==Qt::Key_Enter)) {finishPolygon();e->accept();}
    else if(m_selecting && m_selectionKind==3 && e->key()==Qt::Key_Backspace) {if(!m_selectionPoints.isEmpty())m_selectionPoints.removeLast();if(m_selectionPoints.isEmpty())cancelSelectionDrag();else emit selectionDragChanged();e->accept();}
    else if (e->key() == Qt::Key_Alt) {setAltHeld(true); e->accept(); }
    else if (e->key() == Qt::Key_Control) {setCtrlHeld(true); e->accept(); }
    else if (e->key() == Qt::Key_Escape && m_client && m_client->transformActive()) {
        if(!e->isAutoRepeat())m_client->finishTransform(false);
        e->accept();
    }
    else if (e->key() == Qt::Key_Escape) { if(m_recordShape){m_recordShape=m_previewShape=false;emit shapeAbort();} if(m_moving)cancelLayerMove("move.cancel.Escape");else if(m_client && m_client->liquifyActive()){m_client->cancelStroke();m_client->finishLiquify(false);}else if(m_selecting) cancelSelectionDrag();else if (m_client) m_client->cancelStroke(); m_stroke = false; m_tablet = false; m_moving=false; e->accept(); }
    else if(m_client && m_client->moveTool() && !m_moving && e->key()>=Qt::Key_Left && e->key()<=Qt::Key_Down) {
        const int step=e->modifiers().testFlag(Qt::ShiftModifier) ? 10 : 1;
        m_client->moveLayer(m_client->activeLayer(),e->key()==Qt::Key_Left ? -step : e->key()==Qt::Key_Right ? step : 0,
            e->key()==Qt::Key_Up ? -step : e->key()==Qt::Key_Down ? step : 0); e->accept();
    }
    else QQuickItem::keyPressEvent(e);
}
void CanvasItem::keyReleaseEvent(QKeyEvent *e) {
    if (e->key() == Qt::Key_Space) {setKeySpace(false);setSpacePanning(false);applyShortcutCursor();}
    else if (e->key() == Qt::Key_Alt) {setAltHeld(false); e->accept();}
    else if (e->key() == Qt::Key_Control) {setCtrlHeld(false); e->accept();}
    else QQuickItem::keyReleaseEvent(e);
}
void CanvasItem::setAltHeld(bool held) {
    if(m_altHeld==held) return;
    m_altHeld=held;
    m_altReleaseTicks=0;
    if(held)m_shortcutStateTimer.start();
    else if(!m_ctrlHeld)m_shortcutStateTimer.stop();
    if(!held && m_client && !m_client->eyedropperTool())endPicking(false);
    // The eyedropper takes over the pointer: a crosshair instead of the brush outline.
    applyShortcutCursor();
}
void CanvasItem::setCtrlHeld(bool held) {
    if(m_ctrlHeld==held)return;
    m_ctrlHeld=held;
    m_ctrlReleaseTicks=0;
    if(held)m_shortcutStateTimer.start();
    else if(!m_altHeld)m_shortcutStateTimer.stop();
    applyShortcutCursor();
}
void CanvasItem::syncShortcutModifiers(Qt::KeyboardModifiers modifiers,bool latchOnly) {
    const bool alt=modifiers.testFlag(Qt::AltModifier),ctrl=modifiers.testFlag(Qt::ControlModifier);
    if(!latchOnly || alt)setAltHeld(alt);
    if(!latchOnly || ctrl)setCtrlHeld(ctrl);
    if(m_altHeld || m_ctrlHeld)m_shortcutStateTimer.start();
    else m_shortcutStateTimer.stop();
}
Qt::KeyboardModifiers CanvasItem::shortcutCursorModifiers() const {
    return m_cursorShortcutModifiers;
}
Qt::KeyboardModifiers CanvasItem::readShortcutCursorModifiers() const {
    Qt::KeyboardModifiers latched;
    if(m_altHeld)latched|=Qt::AltModifier;
    if(m_ctrlHeld)latched|=Qt::ControlModifier;
    return latched;
}
QCursor CanvasItem::effectiveCursor() const {
    if(m_guideEditing)return Qt::ArrowCursor;
    if(m_client && m_client->bucketBusy())return Qt::BusyCursor;
    const auto shortcut=shortcutCursorModifiers();
    if(m_space || spaceHeld || m_panning)return Qt::OpenHandCursor;
    if(m_client && (m_client->moveTool() || (!m_snapEnabled && shortcut.testFlag(Qt::ControlModifier)) || m_moving) && !m_client->liquifyActive() && !m_client->transformActive())return Qt::SizeAllCursor;
    if(eyedropperCursorVisible() || brushCursorVisible())return Qt::BlankCursor;
    return Qt::CrossCursor;
}
void CanvasItem::refreshShortcutCursor() {
    bool releasedSpace=false;
#ifdef Q_OS_WIN
    // Recover an already accepted hold only. Never acquire Space by polling:
    // a text editor may own its KeyPress, and must keep receiving normal spaces.
    if((m_space || spaceHeld) && !(GetAsyncKeyState(VK_SPACE)&0x8000)) {
        if(++m_spaceReleaseTicks>=2){setKeySpace(false);setSpacePanning(false);releasedSpace=true;}
    } else m_spaceReleaseTicks=0;
#endif
    const auto physical=shortcutModifiersFromSystem();
    if(m_altHeld && !physical.testFlag(Qt::AltModifier)) {
        if(++m_altReleaseTicks>=2){m_altHeld=false;if(m_client && !m_client->eyedropperTool())endPicking(false);}
    } else {
        m_altReleaseTicks=0;
        if(physical.testFlag(Qt::AltModifier))m_altHeld=true;
    }
    if(m_ctrlHeld && !physical.testFlag(Qt::ControlModifier)) {
        if(++m_ctrlReleaseTicks>=2)m_ctrlHeld=false;
    } else {
        m_ctrlReleaseTicks=0;
        if(physical.testFlag(Qt::ControlModifier))m_ctrlHeld=true;
    }
    if(releasedSpace || m_cursorShortcutModifiers!=readShortcutCursorModifiers())applyShortcutCursor();
    else syncWindowCursor();
    updateCursorPoll();
}
void CanvasItem::applyShortcutCursor() {
    updateSamplingDemand();
    m_cursorShortcutModifiers=readShortcutCursorModifiers();
    setCursor(effectiveCursor());
    syncWindowCursor();
    emit brushCursorChanged();
    updateCursorPoll();
}
void CanvasItem::syncWindowCursor() {
    if(!m_observedWindow)return;
    const bool mouseOwnsCursor=!tabletCursorOwner && m_cursorInside && m_interactive
        && isVisible() && isEnabled() && m_observedWindow->isActive()
        && (!m_client || !m_client->transformActive() || m_space || spaceHeld || m_panning);
    // Quick caches the cursor item: restoring the native window cursor does not
    // make setting the same item shape propagate again. Repair both input paths.
    if((tabletCursorOwner==this || mouseOwnsCursor) && m_observedWindow->cursor().shape()!=cursor().shape())
        m_observedWindow->setCursor(cursor());
}
void CanvasItem::updateCursorPoll() {
    if(m_interactive && isVisible() && isEnabled() && (m_cursorInside || m_penOwnsHover || tabletCursorOwner==this || m_altHeld || m_ctrlHeld || m_space || spaceHeld)){if(!m_shortcutStateTimer.isActive())m_shortcutStateTimer.start();}
    else if(!m_altHeld && !m_ctrlHeld && !m_space && !spaceHeld)m_shortcutStateTimer.stop();
}
bool CanvasItem::eventFilter(QObject *watched, QEvent *event) {
    if(rejectTabletInputEvent(event))return true;
    if(tabletContactOwner && !tabletContactOwner->m_tablet)tabletContactOwner.clear();
    if((m_penOwnsHover || tabletCursorOwner==this) && (event->type()==QEvent::MouseMove || event->type()==QEvent::MouseButtonPress)) {
        const auto *mouse=static_cast<QMouseEvent*>(event);
        if(!m_tablet && mouse->source()==Qt::MouseEventNotSynthesized && mouse->pointingDevice()->type()==QInputDevice::DeviceType::Mouse){m_penOwnsHover=false;m_penDevice.clear();setTabletWindowCursor(false);}
    }
    if(watched==m_observedWindow && event->type()==QEvent::Leave && !m_tablet) {setTabletWindowCursor(false);resetCursorSample();m_cursorInside=false;refreshBrushCursor();}

    if(event->type()==QEvent::ApplicationDeactivate){cancelLayerMove("move.cancel.ApplicationDeactivate");stopNavigation();setTabletWindowCursor(false);endPicking();setKeySpace(false);setSpacePanning(false);syncShortcutModifiers(shortcutModifiersFromSystem(),false);refreshBrushCursor();}
    if(watched==m_observedWindow && m_observedWindow && m_observedWindow->isActive() && m_interactive && isVisible() && isEnabled() && m_client && m_client->ready() && !m_client->drawing() && !m_client->textInputFocused()
        && (event->type()==QEvent::KeyPress || event->type()==QEvent::ShortcutOverride)) {
        auto *key=static_cast<QKeyEvent*>(event);const auto modifiers=key->modifiers();
        const bool zoomKey=key->key()==Qt::Key_Plus || key->key()==Qt::Key_Equal || key->key()==Qt::Key_Minus;
        if(zoomKey && modifiers.testFlag(Qt::ControlModifier) && !(modifiers & (Qt::AltModifier|Qt::MetaModifier))) {
            if(event->type()==QEvent::KeyPress)zoomBy(key->key()==Qt::Key_Minus?1./1.25:1.25);
            key->accept();return true;
        }
    }
    if(m_interactive && isVisible() && isEnabled() && (event->type()==QEvent::KeyPress || event->type()==QEvent::KeyRelease)) {
        auto *key=static_cast<QKeyEvent*>(event);
        if((key->key()==Qt::Key_Control || key->key()==Qt::Key_Alt) && !key->isAutoRepeat()) {
            const bool pressed=event->type()==QEvent::KeyPress;
            if(key->key()==Qt::Key_Control)setCtrlHeld(pressed);
            else setAltHeld(pressed);
            return false;
        }
        if(key->key()==Qt::Key_Space && !key->isAutoRepeat()) {
            auto *focused=qobject_cast<QQuickWindow*>(QGuiApplication::focusWindow());
            auto *item=focused?focused->activeFocusItem():nullptr;
            if(event->type()==QEvent::KeyPress && item && item->flags().testFlag(QQuickItem::ItemAcceptsInputMethod)) {
                // Numeric filter fields cannot consume spaces. Keep normal typing in preset names.
                constexpr int numeric=int(Qt::ImhDigitsOnly) | int(Qt::ImhFormattedNumbersOnly);
                if(!m_client || !(m_client->adjustmentActive() || m_client->liquifyActive()) ||
                   !(item->property("inputMethodHints").toInt() & numeric))return false;
            }
            if(tabletCursorOwner && tabletCursorOwner!=this)return false;
            setKeySpace(event->type()==QEvent::KeyPress);setSpacePanning(event->type()==QEvent::KeyPress);applyShortcutCursor();key->accept();return true;
        }
    }
    if(event->type()==QEvent::TabletLeaveProximity){
        if(m_penDevice!=static_cast<QTabletEvent*>(event)->pointingDevice())return false;
        // Drivers can report proximity loss without a final contact release.
        // Finish the accepted samples once, then release every pen-owned gesture.
        if(m_tablet){
            m_snapping=false;
            finishGuided();
            m_liquifyTimer.stop();m_stroke=false;
            cancelLayerMove("move.cancel.proximityOrDeactivate");stopNavigation();cancelSelectionDrag();m_tablet=false;
        }
        if(tabletContactOwner==this)tabletContactOwner.clear();
        m_penDevice.clear();
        setTabletWindowCursor(false);resetCursorSample();endPicking();m_cursorInside=false;refreshBrushCursor();return false;
    }
    const bool tabletEvent=event->type()==QEvent::TabletPress || event->type()==QEvent::TabletMove || event->type()==QEvent::TabletRelease;
    if(tabletEvent) {
        const auto item=qobject_cast<QQuickItem*>(watched);
        const auto receiver=item?item->window():qobject_cast<QQuickWindow*>(watched);
        if(receiver!=m_observedWindow)return false;
    } else if (watched != m_observedWindow) return false;
    if(tabletEvent && tabletContactOwner && tabletContactOwner!=this){
        if(m_cursorInside || tabletCursorOwner==this){
            setTabletWindowCursor(false);resetCursorSample();m_cursorInside=false;refreshBrushCursor();
        }
        return false;
    }
    if(tabletEvent && m_tablet && m_penDevice!=static_cast<QTabletEvent*>(event)->pointingDevice())return false;
    if (event->type() == QEvent::ScreenChangeInternal || event->type() == QEvent::Resize) m_viewTimer.start();
#if QT_VERSION >= QT_VERSION_CHECK(6, 6, 0)
    if (event->type() == QEvent::DevicePixelRatioChange) m_viewTimer.start();
#endif
    if (!m_interactive || !m_client) return false;
    if(event->type()==QEvent::KeyPress && static_cast<QKeyEvent*>(event)->key()==Qt::Key_CapsLock && !static_cast<QKeyEvent*>(event)->isAutoRepeat()) {
#ifndef Q_OS_WIN
        m_capsLock=!m_capsLock;
#endif
        refreshBrushCursor();}
    if(event->type()==QEvent::WindowActivate)syncShortcutModifiers(shortcutModifiersFromSystem(),false);
#ifdef Q_OS_WIN
    if(event->type()==QEvent::WindowActivate)refreshBrushCursor();
#endif
    if (event->type() == QEvent::WindowDeactivate) {
        cancelLayerMove("move.cancel.WindowDeactivate");
        stopNavigation();
        setTabletWindowCursor(false);
        if (m_stroke || m_client->drawing()) m_client->cancelStroke();
        m_snapping=false;
        m_stroke = m_tablet = m_panning = m_moving = false;
        endPicking();syncShortcutModifiers(shortcutModifiersFromSystem(),false);
        setKeySpace(false);setSpacePanning(false);
        m_cursorInside=false;resetCursorSample();refreshBrushCursor();
        cancelSelectionDrag();
    }
    if (event->type() != QEvent::TabletPress && event->type() != QEvent::TabletMove && event->type() != QEvent::TabletRelease) return false;
    if (!isEnabled() || !isVisible()) return false;
    if(!m_tablet)for(auto *popup:QGuiApplication::allWindows())if(popup->isVisible() && (popup->type()==Qt::Popup || popup->property("drawverseMenuOpen").toBool())) {
        // Windows Ink can retain the owner window as tablet target while a
        // native popup covers its canvas. Let menu routing/Quick see it first.
        m_penOwnsHover=true;
        if(m_cursorInside || tabletCursorOwner==this){setTabletWindowCursor(false);resetCursorSample();m_cursorInside=false;refreshBrushCursor();}
        return false;
    }
    // Let Qt Quick synthesize the same pointer gestures used by transform handles.
    if (m_client->transformActive()) { event->ignore(); return false; }
    auto *e = static_cast<QTabletEvent *>(event);
    const auto tabletModifiers=e->modifiers()|(event->type()==QEvent::TabletPress?shortcutModifiersFromSystem():Qt::KeyboardModifiers{});
    if(event->type()==QEvent::TabletPress)syncShortcutModifiers(tabletModifiers,true);
    // Qt Quick may deliver tablet input to an item, whose position is item-local.
    // The global position is shared by both native-window and item delivery paths.
    const QPointF local = mapFromGlobal(e->globalPosition());
    // Let Quick handle pen controls over the canvas. A stroke already in progress keeps its grab.
    const bool onLiquifyBar=m_client->liquifyActive() && property("liquifyBarRect").toRectF().contains(local);
    if(!m_tablet && (!contains(local) || onLiquifyBar || property("guideControlRect").toRectF().contains(local))) {
        if(m_cursorInside || tabletCursorOwner==this){setTabletWindowCursor(false);resetCursorSample();m_cursorInside=false;refreshBrushCursor();}
        return false;
    }
    m_penOwnsHover=true;m_penDevice=e->pointingDevice();
    const auto contact=qScopeGuard([this]{
        if(m_tablet)tabletContactOwner=this;
        else if(tabletContactOwner==this)tabletContactOwner.clear();
    });
    if(event->type()==QEvent::TabletPress)stopNavigation();
    const InputSample s=tabletSample(e,local);
    m_cursorInside=contains(local);m_cursorPosition=local;setTabletWindowCursor(m_cursorInside);setCursorSample(s,e->pointingDevice(),event->type()==QEvent::TabletPress);refreshBrushCursor();
    if(!m_tablet && event->type()==QEvent::TabletMove) {
        if(!m_cursorInside)return false;
        if(m_selecting && m_selectionKind==3)updateSelection(local,e->modifiers());
        e->accept();return true; // avoid synthesized mouse hover replacing pen position
    }
    const bool brushInput=!m_client->liquifyActive() && !m_client->selectionTool() && !m_client->bucketTool() && !m_client->moveTool() && !m_client->eyedropperTool() && !spacePanning() && (m_snapEnabled || !e->modifiers().testFlag(Qt::ControlModifier)) && !e->modifiers().testFlag(Qt::AltModifier);
    if (!m_tablet && (event->type() != QEvent::TabletPress || !contains(local) || (!documentRect().contains(local) && !brushInput && !m_client->liquifyActive()))) return false;
    if(m_panning || spacePanning()) {
        if(event->type()==QEvent::TabletPress){beginPan(local);m_tablet=true;}
        else if(event->type()==QEvent::TabletMove){movePan(local);}
        else {m_tablet=false;endPan();}
        e->accept();return true;
    }
    if(!m_client->liquifyActive() && ((m_pickMoving && m_moving) || (!m_snapEnabled && event->type()==QEvent::TabletPress && e->modifiers().testFlag(Qt::ControlModifier)))) {
        if(event->type()==QEvent::TabletPress){forceActiveFocus();m_tablet=beginLayerMove(local,true);}
        else if(event->type()==QEvent::TabletMove)updateLayerMove(local);
        else if(event->type()==QEvent::TabletRelease){finishLayerMove(local);m_tablet=false;}
        e->accept();return true;
    }
    if(!m_client->liquifyActive() && (m_picking || ((m_altHeld || m_client->eyedropperTool()) && !m_client->selectionTool() && !m_client->moveTool()))) {
        if(event->type()==QEvent::TabletPress){beginPicking(local);m_tablet=true;}
        else if(event->type()==QEvent::TabletMove)updatePicking(local);
        else if(event->type()==QEvent::TabletRelease){updatePicking(local);endPicking(false);}
        e->accept();return true;
    }
    if(!m_client->liquifyActive() && (m_client->selectionTool()==5)) {
        if(event->type()==QEvent::TabletPress){const bool add=e->modifiers().testFlag(Qt::ShiftModifier),sub=e->modifiers().testFlag(Qt::AltModifier);forceActiveFocus();m_client->selectWand(documentPoint(local),add?(sub?3:1):(sub?2:m_client->wandOperation()));m_tablet=true;}
        else if(event->type()==QEvent::TabletRelease)m_tablet=false;
        e->accept();return true;
    }
    if(!m_client->liquifyActive() && (m_client->selectionTool() || m_selecting)) {
        if(event->type()==QEvent::TabletPress) {forceActiveFocus();m_tablet=beginSelection(local,e->modifiers());}
        else if(event->type()==QEvent::TabletMove) updateSelection(local,e->modifiers());
        else if(event->type()==QEvent::TabletRelease) {finishSelection(local,e->modifiers());m_tablet=false;}
        e->accept();return true;
    }
    if(!m_client->liquifyActive() && (m_client->bucketTool())) {
        if(event->type()==QEvent::TabletPress){forceActiveFocus();m_client->bucketFill(documentPoint(local));m_tablet=true;}
        else if(event->type()==QEvent::TabletRelease)m_tablet=false;
        e->accept();return true;
    }
    if(!m_client->liquifyActive() && (m_client->moveTool() || m_moving)) {
        if(event->type()==QEvent::TabletPress) m_tablet=beginLayerMove(local);
        else if(event->type()==QEvent::TabletMove)updateLayerMove(local);
        else if(event->type()==QEvent::TabletRelease) { finishLayerMove(local); m_tablet=false; }
        e->accept(); return true;
    }
    if (event->type() == QEvent::TabletPress) {
        forceActiveFocus();
        if(!m_stroke || !m_client->drawing()) {
            if(m_client->drawing())m_client->endStroke();
            m_stroke=beginGuided(s,tabletModifiers.testFlag(Qt::ControlModifier));
        }
        m_tablet=m_stroke;
        if(m_stroke && m_client->liquifyActive())m_liquifyTimer.start();
    } else if (event->type() == QEvent::TabletMove && (m_stroke || m_client->drawing())) {
        // A duplicate press must not detach the canvas from an accepted stroke.
        m_stroke=true;m_tablet=true;moveGuided(s);
    } else if (event->type() == QEvent::TabletRelease) {
        finishGuided();
        m_tablet=m_stroke=false;
    }
    refreshBrushCursor();e->accept(); return true;
}
