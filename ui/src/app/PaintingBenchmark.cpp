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
#include <QJsonObject>
#include <QQuickWindow>
#include <QTimer>
#include <algorithm>
#include <cmath>
#include <memory>
#include <vector>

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
    };
    QObject::connect(&client,&PaintCoreClient::stopped,&window,[]{QCoreApplication::exit(0);});
    auto r=std::make_shared<Run>();
    auto *timer=new QTimer(&client);
    timer->setTimerType(Qt::PreciseTimer);
    QObject::connect(&window,&QQuickWindow::frameSwapped,&client,[r,&client,timer,output] {
        if(r->stage<2 || r->stage>3 || !r->samples)return;
        const auto frame=r->observer->snapshot().identity;
        if(!frame.valid || frame.generation!=client.generation())return;
        const auto now=r->clock.elapsed();
        if(frame.revision>r->shown){
            r->gaps.push_back(double(now-r->last));r->last=now;r->shown=frame.revision;
        }
        if(r->stage!=3 || r->done<0 || frame.revision<client.revision())return;
        if(r->finalSwap<0)r->finalSwap=now;
        if(!frame.composition && client.gpuCompositionEnabled())return;
        r->stage=4;timer->stop();
        QJsonObject report{{"samples",r->samples},{"updates",int(r->gaps.size())},{"gpu",frame.composition},
            {"input_ms",r->end},{"backend_after_release_ms",r->done-r->end},{"swap_after_release_ms",r->finalSwap-r->end},{"full_after_release_ms",now-r->end},
            {"gap_p95_ms",percentile(r->gaps,.95)},{"zoom",frame.zoom},{"error",client.lastError()}};
        QFile file(output);if(file.open(QIODevice::WriteOnly))file.write(QJsonDocument(report).toJson());
        client.shutdown();
    });
    QObject::connect(timer,&QTimer::timeout,&client,[r,&client,&window] {
        if(!client.ready())return;
        if(r->stage==0){client.newDocument(8888,6666);r->stage=1;return;}
        if(r->stage==1){
            if(client.documentWidth()!=8888)return;
            for(auto *canvas:window.findChildren<CanvasItem*>()){
                if(canvas->client()!=&client || !canvas->interactive() || !canvas->isVisible())continue;
                canvas->observePresentation(r->observer);canvas->fitToView();canvas->update();
                client.setBrushRadius(1000);client.setBrushSpacing(.14);client.brushLibrary()->setHardness(0);
                r->stage=2;r->clock.start();return;
            }
            return;
        }
        if(r->stage==2){
            if(!r->samples){
                if(r->clock.elapsed()<1200 || !r->observer->snapshot().identity.valid)return;
                r->shown=client.revision();r->clock.restart();
            }
            const auto i=r->samples;
            InputSample sample;sample.position={4444.+140.*(8-std::abs((i+8)%32-16)),3333.};
            sample.pressure=1;sample.tool=PAINT_TOOL_MOUSE;sample.timestamp=r->clock.nsecsElapsed();
            if(!i){if(!client.beginStroke(sample))return;}else client.strokeTo(sample);
            if(++r->samples==49){client.endStroke();r->end=r->clock.elapsed();r->stage=3;}
        }else if(r->stage==3 && client.undoDepth() && r->done<0){
            r->done=r->clock.elapsed();window.update();
        }
    });
    timer->start(8);
    QTimer::singleShot(30000,&client,[timer,&client]{timer->stop();client.shutdown();});
}

void startPaintingBenchmark(PaintCoreClient &client,QQuickWindow &window,const QString &output) {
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
