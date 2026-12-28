#include "app/PaintingBenchmark.h"
#include "engine/PaintCoreClient.h"
#include "canvas/CanvasItem.h"
#include "canvas/CanvasPresentationObservation.h"
#include "brushes/BrushLibrary.h"
#include "paint_api.h"
#include <QCoreApplication>
#include <QElapsedTimer>
#include <QFile>
#include <QJsonDocument>
#include <QJsonArray>
#include <QJsonObject>
#include <QQuickWindow>
#include <QTimer>
#include <QMouseEvent>
#include <QPointer>
#include <algorithm>
#include <cmath>
#include <memory>
#include <vector>

#ifdef Q_OS_WIN
#include <qt_windows.h>
#include <thread>
#include <atomic>
struct NativeStroke : QObject {
    using Clock=std::chrono::steady_clock;
    std::atomic<bool> stop{false}, ended{false};
    QString status;
    struct End {NativeStroke *test; ~End(){test->ended=true;}};
    std::thread worker;
    int moves=0, sent=0;
    double duration=0;
    Clock::time_point release;
    bool pressed=false,finished=false;
    ~NativeStroke() override {stop=true;if(worker.joinable())worker.join();}
    bool eventFilter(QObject*,QEvent *e) override {
        if(e->type()==QEvent::MouseButtonPress)pressed=true;
        if(pressed && !finished && e->type()==QEvent::MouseMove)++moves;
        if(pressed && e->type()==QEvent::MouseButtonRelease)finished=true;
        return false;
    }
    void start(QQuickWindow &w, CanvasItem &canvas,int hz){
        auto hwnd=reinterpret_cast<HWND>(w.winId());
        auto point=[&](QPointF doc){
            auto p=canvas.mapToScene(canvas.documentRect().topLeft()+doc*canvas.zoom())*w.devicePixelRatio();
            POINT pt{qRound(p.x()),qRound(p.y())};ClientToScreen(hwnd,&pt);return pt;
        };
        auto a=point({1800,1800}),b=point({7088,4866});
        w.installEventFilter(this);
        worker=std::thread([this,hwnd,a,b,hz]{
            End end{this};
            const int x=GetSystemMetrics(SM_XVIRTUALSCREEN),y=GetSystemMetrics(SM_YVIRTUALSCREEN);
            const int width=GetSystemMetrics(SM_CXVIRTUALSCREEN),height=GetSystemMetrics(SM_CYVIRTUALSCREEN);
            auto safe=[&](POINT p){return !stop && GetForegroundWindow()==hwnd && GetAncestor(WindowFromPoint(p),GA_ROOT)==hwnd;};
            auto input=[&](POINT p,DWORD flags){
                INPUT in{};in.type=INPUT_MOUSE;in.mi.dwFlags=flags;
                in.mi.dx=LONG((p.x-x+.5)*65536/width);in.mi.dy=LONG((p.y-y+.5)*65536/height);
                return SendInput(1,&in,sizeof(in))==1;
            };
            status=QString("focus=%1 start=%2,%3 %4 end=%5,%6 %7").arg(GetForegroundWindow()==hwnd).arg(a.x).arg(a.y).arg(safe(a)).arg(b.x).arg(b.y).arg(safe(b));
            POINT saved{};
            if(!GetCursorPos(&saved) || !safe(a) || !safe(b) || (GetAsyncKeyState(VK_LBUTTON)&0x8000))return;
            constexpr DWORD move=MOUSEEVENTF_ABSOLUTE|MOUSEEVENTF_VIRTUALDESK|MOUSEEVENTF_MOVE;
            if(!input(a,move))return;
            status+=" moved";Sleep(25);
            POINT p{};
            if(!GetCursorPos(&p)||!safe(p)||abs(p.x-a.x)>1||abs(p.y-a.y)>1)return;
            status+=" positioned";const auto begin=Clock::now();
            if(!input(a,MOUSEEVENTF_LEFTDOWN))return;
            const int steps=hz/5;
            for(int i=1;i<=steps;i++){
                const auto due=begin+std::chrono::nanoseconds(1000000000LL*i/hz);
                while(Clock::now()<due)YieldProcessor();
                const double t=double(i)/steps;
                POINT pt{qRound(a.x+(b.x-a.x)*t),qRound(a.y+(b.y-a.y)*t)};
                if(!safe(pt)||!input(pt,move))break;
                ++sent;
            }
            release=Clock::now();
            input({},MOUSEEVENTF_LEFTUP);
            duration=std::chrono::duration<double,std::milli>(release-begin).count();
            if(sent==steps && safe(b))SetCursorPos(saved.x,saved.y);
        });
    }
};
#endif
namespace {
struct Measurement {
    QElapsedTimer clock;
    std::vector<double> frameGaps,tickGaps;
    qint64 lastFrame=-1,lastTick=0,inputEnd=0;
    quint64 revision=0;
    int sample=0,stage=0,frames=0,presentations=0;
};
double percentile(std::vector<double> values,double fraction) {
    if(values.empty()) return 0;
    std::sort(values.begin(),values.end());
    return values[static_cast<size_t>(fraction*static_cast<double>(values.size()-1))];
}
}

// Measure real canvas adoptions without requesting an additional CPU viewport.
static void strokeLatency(PaintCoreClient &client,QQuickWindow &window,QString output) {
    struct Run {
        QElapsedTimer clock;
        std::shared_ptr<CanvasPresentationObservation> observer=std::make_shared<CanvasPresentationObservation>();
        int stage=0, samples=0;
        qint64 end=0, done=-1, last=0, finalSwap=-1;
        quint64 shown=0;
        std::vector<double> gaps;
#ifdef Q_OS_WIN
        int hz=qEnvironmentVariableIntValue("DV_NATIVE_HZ");
        NativeStroke native;
#endif
        QPointer<CanvasItem> target;
        bool interior=qEnvironmentVariableIsSet("DV_STROKE_INTERIOR");
        bool diagonal=qEnvironmentVariableIsSet("DV_STROKE_DIAGONAL");
        int interval=8;
        int steps=48, layers=1, history=0, populated=1;
        quint64 baseSequence=0;
        std::vector<double> dispatchUs, earlyGaps, lateGaps, earlyPending, latePending;
    };
    QObject::connect(&client,&PaintCoreClient::stopped,&window,[]{QCoreApplication::exit(0);});
    auto r=std::make_shared<Run>();
    if(const int n=qEnvironmentVariableIntValue("DV_STROKE_STEPS");n>0)r->steps=std::clamp(n,4,1024);
    if(const int n=qEnvironmentVariableIntValue("DV_STROKE_LAYERS");n>0)r->layers=std::clamp(n,1,16);
    auto *timer=new QTimer(&client);
    timer->setTimerType(Qt::PreciseTimer);
    QObject::connect(&window,&QQuickWindow::frameSwapped,&client,[r,&client,&window,timer,output] {
        if(r->stage<2 || r->stage>3 || !r->samples)return;
        const auto frame=r->observer->snapshot().identity;
        if(!frame.valid || frame.generation!=client.generation())return;
        const auto now=r->clock.elapsed();
        if(frame.revision>r->shown){
            const double gap=double(now-r->last);
            if(r->stage==2)(r->samples<=r->steps/2?r->earlyGaps:r->lateGaps).push_back(gap);
            r->gaps.push_back(gap);r->last=now;r->shown=frame.revision;
        }
        if(r->stage!=3 || r->done<0 || frame.revision<client.revision())return;
        if(r->finalSwap<0)r->finalSwap=now;
        if(!frame.composition && client.gpuCompositionEnabled())return;
        r->stage=4;timer->stop();
        QJsonObject report{{"samples",r->samples},{"updates",int(r->gaps.size())},{"gpu",frame.composition},
            {"window_input",bool(r->target)},{"dispatch_p95_us",percentile(r->dispatchUs,.95)},{"layers",r->layers},{"first_half_updates",int(r->earlyGaps.size())},{"second_half_updates",int(r->lateGaps.size())},
            {"first_half_gap_p95_ms",percentile(r->earlyGaps,.95)},{"second_half_gap_p95_ms",percentile(r->lateGaps,.95)},
            {"first_half_unacked_p95",percentile(r->earlyPending,.95)},{"second_half_unacked_p95",percentile(r->latePending,.95)},
            {"input_ms",r->end},{"backend_after_release_ms",r->done-r->end},{"swap_after_release_ms",r->finalSwap-r->end},{"full_after_release_ms",now-r->end},
            {"gap_p95_ms",percentile(r->gaps,.95)},{"zoom",frame.zoom},{"error",client.lastError()}};
        for(auto *canvas:window.findChildren<CanvasItem*>()){
            if(canvas->client()!=&client || !canvas->interactive() || !canvas->isVisible())continue;
            const auto stats=canvas->compositionStatistics();
            for(auto key:{"pressureTiles","pressureContinued","planeTiles"})
                report[key]=double(stats.value(key).toULongLong());
            break;
        }
#ifdef Q_OS_WIN
        if(r->hz){
            // Native delivery may coalesce samples. Direct dispatch and
            // per-sample queue estimates do not apply to this driver.
            for(auto key:{"dispatch_p95_us","first_half_unacked_p95","second_half_unacked_p95",
                          "first_half_gap_p95_ms","second_half_gap_p95_ms","first_half_updates","second_half_updates"})
                report.remove(key);
            report["requested_hz"]=r->hz;
            if(r->target){
                report["raw_reports"]=r->target->rawReports();
                report["raw_points"]=r->target->rawPoints();
            }
            report["sent"]=r->native.sent;report["qt_moves"]=r->native.moves;
            report["send_ms"]=r->native.duration;
            report["actual_hz"]=r->native.sent*1000./r->native.duration;
            report["native_swap_ms"]=std::chrono::duration<double,std::milli>(NativeStroke::Clock::now()-r->native.release).count()-(now-r->finalSwap);
        }
#endif
        QFile file(output);if(file.open(QIODevice::WriteOnly))file.write(QJsonDocument(report).toJson());
        client.shutdown();
    });
    QObject::connect(timer,&QTimer::timeout,&client,[r,&client,&window] {
        if(!client.ready())return;
        if(r->stage==0){client.newDocument(8888,6666);r->stage=1;return;}
        if(r->stage==1){
            if(client.documentWidth()!=8888)return;
            if(client.layerEditBusy())return;
            const auto count=client.layers().size();
            // Populate intermediate layers before timing. The first is a white
            // background and the last is the measured stroke's target.
            if(count<r->layers){
                if(count>r->populated){
                    client.setBrushRadius(1000);
                    client.setBrushColor(QColor("#3475a0"));
                    InputSample seed;
                    seed.pressure=1;seed.tool=PAINT_TOOL_MOUSE;
                    seed.position={2400.+(count%5)*960.,2900.+(count%3)*420.};
                    r->history=client.undoDepth();
                    if(!client.beginStroke(seed))return;
                    seed.position.rx()+=560.;seed.timestamp=32000000;
                    client.strokeTo(seed);client.endStroke();r->stage=5;
                }else client.addLayer(QStringLiteral("Benchmark %1").arg(count+1));
                return;
            }
            if(r->layers>1)client.setBrushColor(Qt::black);
            for(auto *canvas:window.findChildren<CanvasItem*>()){
                if(canvas->client()!=&client || !canvas->interactive() || !canvas->isVisible())continue;
                if(qEnvironmentVariableIsSet("DV_WINDOW_MOUSE") || qEnvironmentVariableIsSet("DV_NATIVE_HZ"))r->target=canvas;
                canvas->observePresentation(r->observer);canvas->fitToView();canvas->update();
                client.setBrushRadius(1000);client.setBrushSpacing(.14);client.brushLibrary()->setHardness(0);
                if(qEnvironmentVariableIsSet("DV_PRESSURE_MASK")){
                    const int mask=qEnvironmentVariableIntValue("DV_PRESSURE_MASK");
                    client.brushLibrary()->setPressureSize(false);
                    client.brushLibrary()->setPressureOpacity(mask&1);
                    client.brushLibrary()->setPressureFlow(mask&2);
                }
                r->stage=2;r->clock.start();return;
            }
            return;
        }
        if(r->stage==5){
            if(client.undoDepth()>r->history){++r->populated;r->stage=1;}
            return;
        }
        if(r->stage==2){
            const auto completed=client.moveObservation().value("completedSequence").toULongLong();
            if(!r->samples){
                if(r->clock.elapsed()<1200 || !r->observer->snapshot().identity.valid)return;
                r->history=client.undoDepth();r->baseSequence=completed;
                r->shown=client.revision();r->clock.restart();
#ifdef Q_OS_WIN
                if(r->hz){
                    if(!r->target || (r->hz!=8000 && r->hz!=1000)){client.shutdown();return;}
                    r->samples=1;
                    r->native.start(window,*r->target,r->hz);
                    return;
                }
#endif
            }else{
                // Acknowledgements arrive through the GUI and include publication delay.
                const auto issued=r->baseSequence+quint64(r->samples);
                (r->samples<=r->steps/2?r->earlyPending:r->latePending).push_back(
                    double(issued-std::min<quint64>(issued,completed)));
            }
#ifdef Q_OS_WIN
            if(r->hz){
                if(r->native.ended && !r->native.finished && r->clock.elapsed()>1000){
                    qWarning()<<r->native.status;
                    client.shutdown();return;
                }
                r->samples=1+r->native.moves;
                if(r->native.finished && r->native.ended){
                    r->native.worker.join();
                    if(r->native.sent!=r->hz/5){client.shutdown();return;}
                    r->stage=3;r->end=r->clock.elapsed();
                    r->native.duration=std::max(.001,r->native.duration);
                }
                return;
            }
#endif
            // A delayed GUI tick must not slow the simulated hand.
            const int due=std::min(r->steps,int(r->clock.elapsed()/r->interval));
            while(r->samples<=due && r->stage==2){
            const auto i=r->samples;
            InputSample sample;sample.position={4444.+140.*(8-std::abs((i+8)%32-16)),3333.};
            if(r->diagonal){const double t=double(i)/r->steps;sample.position=r->interior?QPointF(1800.+5288.*t,1800.+3066.*t):QPointF(8.+8872.*t,8.+6650.*t);}
            sample.pressure=1;sample.tool=PAINT_TOOL_MOUSE;sample.timestamp=r->clock.nsecsElapsed();
            if(qEnvironmentVariableIsSet("DV_PRESSURE_SWEEP")){
                sample.tool=PAINT_TOOL_PEN;sample.capabilities=PAINT_INPUT_PRESSURE;
                sample.pressure=float(.25+.7*std::sin(i*3.14159265/r->steps));
            }
            const auto start=r->clock.nsecsElapsed();
            if(r->target){
                const auto pos=r->target->mapToScene(r->target->documentRect().topLeft()+sample.position*r->target->zoom());
                auto send=[&](QEvent::Type type){
                    QMouseEvent e(type,pos,pos,window.mapToGlobal(pos),
                        type==QEvent::MouseMove?Qt::NoButton:Qt::LeftButton,
                        type==QEvent::MouseButtonRelease?Qt::NoButton:Qt::LeftButton,Qt::NoModifier);
                    QCoreApplication::sendEvent(&window,&e);
                };
                send(i?QEvent::MouseMove:QEvent::MouseButtonPress);
                if(!i && !client.drawing()){client.shutdown();return;}
                if(i==r->steps)send(QEvent::MouseButtonRelease);
            }else if(!i){if(!client.beginStroke(sample))return;}else client.strokeTo(sample);
            if(i && i<r->steps)r->dispatchUs.push_back((r->clock.nsecsElapsed()-start)/1000.);
            if(++r->samples==r->steps+1){if(!r->target)client.endStroke();r->end=r->clock.elapsed();r->stage=3;}
            }
        }else if(r->stage==3 && client.undoDepth()>r->history && r->done<0){
            r->done=r->clock.elapsed();window.update();
        }
    });
    const int interval=qEnvironmentVariableIntValue("DV_STROKE_INTERVAL_MS");
    r->interval=interval>0 ? std::clamp(interval,1,16) : 8;
    timer->start(r->interval);
    QTimer::singleShot(std::max(30000,r->steps*120),&client,[timer,&client]{timer->stop();client.shutdown();});
}

static void airbrushDemo(PaintCoreClient &client,QQuickWindow &window,const QString &output) {
    struct Demo {
        enum Phase { Start, Setup, Pause, Draw, Commit, Undo, WaitUndo } phase=Start;
        QElapsedTimer clock;
        int round=0,stroke=0,sample=0,base=0;
        bool compare=qEnvironmentVariableIsSet("DV_AIRBRUSH_COMPARE");
        bool sameColor=qEnvironmentVariableIsSet("DV_AIRBRUSH_SAME_COLOR");
        bool enabled=qEnvironmentVariableIntValue("DV_AIRBRUSH_COMPARE")!=0 || !compare;
        qint64 drawStart=0;
        QJsonArray draws,undos,settings;
        QPointer<CanvasItem> canvas;
        qint64 since=0;
    };
    auto d=std::make_shared<Demo>();
    QObject::connect(&client,&PaintCoreClient::stopped,&window,[]{QCoreApplication::exit(0);});
    d->clock.start();
    auto *timer=new QTimer(&client);
    timer->setTimerType(Qt::PreciseTimer);
    QObject::connect(timer,&QTimer::timeout,&client,[d,timer,&client,&window,output]{
        const auto now=d->clock.elapsed();
        auto finish=[&](QString error){
            timer->stop();
            QFile report(output);
            if(report.open(QIODevice::WriteOnly))
                report.write(QJsonDocument(QJsonObject{{"rounds",d->round},{"duration_ms",now},
                    {"composition",QJsonObject::fromVariantMap(d->canvas?d->canvas->compositionStatistics():QVariantMap{})},
                    {"airbrush",d->enabled},{"same_color",d->sameColor},{"draw_ms",d->draws},{"undo_ms",d->undos},{"settings",d->settings},
                    {"error",error},{"engine_error",client.lastError()}}).toJson());
            client.shutdown();
        };
        auto next=[&](Demo::Phase phase){d->phase=phase;d->since=now;};
        if(now-d->since>30000)return finish("Timeout in phase "+QString::number(d->phase));
        if(!client.ready() || !client.brushLibraryReady())return;
        switch(d->phase){
        case Demo::Start:
            client.newDocument(8888,6666);
            next(Demo::Setup);
            break;
        case Demo::Setup:
            if(client.documentWidth()!=8888 || client.layerEditBusy())return;
            for(auto *canvas:window.findChildren<CanvasItem*>()){
                if(canvas->client()!=&client || !canvas->interactive() || !canvas->isVisible())continue;
                canvas->fitToView();
                d->canvas=canvas;
                client.setBrushRadius(1000);
                client.setBrushSpacing(.14);
                client.brushLibrary()->setHardness(0);
                if(!client.brushLibrary()->setAirbrush({{"model","time-interval-v1"},{"enabled",d->enabled},{"intervalMs",qEnvironmentVariableIntValue("DV_AIRBRUSH_COMPARE")==2?1000.:50.}}))
                    return finish("Airbrush unavailable");
                d->base=client.undoDepth();
                next(Demo::Pause);
                return;
            }
            break;
        case Demo::Pause:{
            if(now-d->since<(d->stroke?220:750))return;
            static const QColor colors[]={"#1976bc","#eb7930","#7843b7","#10967c"};
            client.setBrushColor(colors[d->sameColor?0:d->stroke]);
            auto *lib=client.brushLibrary();
            d->settings.append(QJsonArray{lib->selectedId(),lib->radius(),lib->spacing(),lib->hardness(),lib->airbrush().value("enabled").toBool(),lib->airbrush().value("intervalMs").toDouble()});
            d->sample=0;
            next(Demo::Draw);
            d->drawStart=now;
            break;
        }
        case Demo::Draw:{
            constexpr double tau=6.283185307179586;
            const int steps=d->stroke==0?240:d->stroke==3?200:100;
            const int due=std::min(steps,int((now-d->since)/2));
            while(d->sample<=due){
                const double t=double(d->sample)/steps;
                InputSample s{};
                s.tool=PAINT_TOOL_MOUSE;s.pressure=1;
                s.timestamp=(d->since+d->sample*2)*1000000LL;
                switch(d->stroke){
                case 0:s.position={2700.+1500.*std::cos(tau*t),2600.+1500.*std::sin(tau*t)};break;
                case 1:s.position={1200.+6488.*t,1300.};break;
                case 2:s.position={1800.+5288.*t,1800.+3066.*t};break;
                default:s.position={1100.+6688.*t,4940.+700.*std::sin(2*tau*t)};break;
                }
                if(!d->sample){
                    if(!client.beginStroke(s))return finish("Stroke rejected");
                }else client.strokeTo(s);
                ++d->sample;
            }
            if(d->sample>steps){client.endStroke();next(Demo::Commit);}
            break;
        }
        case Demo::Commit:
            if(client.drawing() || client.undoDepth()!=d->base+d->stroke+1)return;
            d->draws.append(now-d->drawStart);
            next(++d->stroke==4?Demo::Undo:Demo::Pause);
            break;
        case Demo::Undo:
            if(now-d->since<(d->stroke==4?600:180) || client.layerEditBusy())return;
            client.undo();
            next(Demo::WaitUndo);
            break;
        case Demo::WaitUndo:
            if(client.undoDepth()!=d->base+d->stroke-1 || client.layerEditBusy())return;
            d->undos.append(now-d->since);
            if(--d->stroke){next(Demo::Undo);return;}
            if(++d->round==(d->compare?1:10))return finish({});
            next(Demo::Pause);
            break;
        }
    });
    timer->start(2);
}

void startPaintingBenchmark(PaintCoreClient &client,QQuickWindow &window,const QString &output) {
    if(qEnvironmentVariableIsSet("DV_AIRBRUSH_DEMO"))return airbrushDemo(client,window,output);
    if(qEnvironmentVariableIsSet("DV_STROKE_LATENCY"))return strokeLatency(client,window,output);
    auto state=std::make_shared<Measurement>();
    auto *timer=new QTimer(&client); timer->setInterval(8); timer->setTimerType(Qt::PreciseTimer);
    QObject::connect(&client,&PaintCoreClient::frameChanged,&client,[state,&client] {
        if(state->stage!=1 && state->stage!=2) return;
        if(client.frameRevision()==state->revision) return;
        state->revision=client.frameRevision(); const auto now=state->clock.elapsed();
        if(state->lastFrame>=0) state->frameGaps.push_back(static_cast<double>(now-state->lastFrame));
        state->lastFrame=now; ++state->frames;
    });
    QObject::connect(&window,&QQuickWindow::frameSwapped,&client,[state] {if(state->stage==1 || state->stage==2) ++state->presentations;});
    QObject::connect(timer,&QTimer::timeout,&client,[state,timer,&client,&window,output] {
        if(state->stage==0) {
            if(!client.ready() || client.frame().isNull()) return;
            client.setBrushRadius(24); client.setBrushColor(QColor("#2ea99d"));
            state->clock.start(); state->stage=1; state->revision=client.frameRevision();
        }
        const auto now=state->clock.elapsed();
        if(state->stage==1) {
            if(state->sample>0) state->tickGaps.push_back(static_cast<double>(now-state->lastTick));
            state->lastTick=now;
            const int i=state->sample,step=i%100,row=i/100;
            InputSample s; s.position={80.+step*8.,80.+row*85.+std::sin(step*.08)*30.};
            s.pressure=static_cast<float>(.25+.7*std::sin((step+1)*3.14159265/200));s.tool=1;s.capabilities=1;
            if(step==0) {if(!client.beginStroke(s)) {timer->stop();client.shutdown();return;}}
            else client.strokeTo(s);
            if(step==99) client.endStroke();
            if(++state->sample==600) {state->stage=2;state->inputEnd=now;}
        } else if(state->stage==2 && !client.drawing() && client.undoDepth()==6 && client.frameRevision()>=client.revision()) {
            state->stage=3;timer->stop();
            const QJsonObject report{{"samples",state->sample},{"frame_updates",state->frames},{"presentations",state->presentations},
                {"duration_ms",now},{"catchup_ms",now-state->inputEnd},{"frame_gap_p50_ms",percentile(state->frameGaps,.5)},
                {"frame_gap_p95_ms",percentile(state->frameGaps,.95)},{"gui_tick_p95_ms",percentile(state->tickGaps,.95)},
                {"dpr",window.devicePixelRatio()},{"output_width",client.frame().width()},{"output_height",client.frame().height()},
                {"error",client.lastError()}};
            QFile file(output); if(file.open(QIODevice::WriteOnly)) file.write(QJsonDocument(report).toJson());
            else qWarning("Painting benchmark report could not be written");
            client.shutdown();
        }
    });
    timer->start();QTimer::singleShot(30000,&client,[&client,timer]{timer->stop();client.shutdown();});
}
