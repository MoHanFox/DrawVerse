#include <QCryptographicHash>
#include "platform/UiResources.h"
#include "brushes/BrushLibrary.h"
#include "canvas/CanvasItem.h"
#include "canvas/CanvasPresentationObservation.h"
#include "canvas/CompositionNode.h"
#include "canvas/ResidentPreviewTextures.h"
#include "canvas/LiquifyPreviewNode.h"
#include <QtTest>
#include <QtEndian>
#include <QQuickWindow>
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickTextDocument>
#include <QSGRendererInterface>
#include <QTemporaryDir>
#include <QFile>
#include <QDir>
#include <QJsonDocument>
#include <QJsonArray>
#include <QScopeGuard>
#include <QSettings>
#include <QWheelEvent>
#include <array>
#include <cmath>
#include <cstring>

namespace {
using Pixel=std::array<float,4>;
Pixel sample(const CompositionPacket &p,const PaintCompositionNode &node,int x,int y){
    const qint64 lx=qint64(x)-node.offset_x,ly=qint64(y)-node.offset_y;
    const int tx=int(std::floor(double(lx)/64)),ty=int(std::floor(double(ly)/64));
    for(quint32 i=node.first_tile;i<node.first_tile+node.tile_count;++i){
        if(p.tiles[int(i)].tile_x!=tx || p.tiles[int(i)].tile_y!=ty)continue;
        Pixel value{};const auto *at=p.data[int(i)]->bytes.constData()+((ly-qint64(ty)*64)*64+lx-qint64(tx)*64)*16;
        std::memcpy(value.data(),at,16);return value;
    }
    return lx>=0 && ly>=0 && lx<node.white_width && ly<node.white_height?Pixel{1,1,1,1}:Pixel{};
}
Pixel reference(const CompositionPacket &p,int x,int y){
    Pixel result{};
    for(const auto &node:p.nodes){
        if(node.kind!=0 || !node.visible)continue;
        auto value=sample(p,node,x,y);
        if(node.mask_index<quint32(p.nodes.size())){
            const auto &mask=p.nodes[int(node.mask_index)];
            if(mask.visible){const float coverage=1-sample(p,mask,x,y)[3]*mask.opacity;for(auto &c:value)c*=coverage;}
        }
        for(auto &c:value)c*=node.opacity*node.fill;
        for(int c=0;c<4;++c)result[c]=value[c]+result[c]*(1-value[3]);
    }
    return result;
}
int difference(const QImage &a,const QImage &b){
    if(a.size()!=b.size())return 256;
    int maximum=0;const auto x=a.convertToFormat(QImage::Format_RGBA8888),y=b.convertToFormat(QImage::Format_RGBA8888);
    for(int row=0;row<x.height();++row)for(int col=0;col<x.width()*4;++col)
        maximum=std::max(maximum,std::abs(int(x.constScanLine(row)[col])-int(y.constScanLine(row)[col])));
    return maximum;
}
void save(const QString &name,const QJsonObject &data){
    const auto directory=qEnvironmentVariable("DRAWVERSE_G2_REPORT_DIR");if(directory.isEmpty())return;
    QFile file(directory+"/"+name+".json");if(file.open(QIODevice::WriteOnly))file.write(QJsonDocument(data).toJson());
}
bool writeLinearCapture(const CompositionPacket &packet,const QByteArray &linear,const QString &name){
    if(linear.size()!=96*64*16)return false;
    QByteArray capture("G4L1",4);const auto u32=[&](quint32 v){v=qToLittleEndian(v);capture.append(reinterpret_cast<const char*>(&v),4);};
    const auto f32=[&](float v){quint32 bits;std::memcpy(&bits,&v,4);u32(bits);};
    u32(96);u32(64);quint32 count=0;for(const auto &n:packet.nodes)if(n.kind==0 && n.visible)++count;u32(count);
    for(const auto &node:packet.nodes)if(node.kind==0 && node.visible){
        const auto *m=node.mask_index<quint32(packet.nodes.size())?&packet.nodes[int(node.mask_index)]:nullptr;
        u32(quint32(node.reserved));f32(node.opacity);f32(node.fill);f32(m && m->visible?m->opacity:0);
        for(int y=0;y<64;++y)for(int x=0;x<96;++x){const auto s=sample(packet,node,x,y);for(float c:s)f32(c);f32(m && m->visible?sample(packet,*m,x,y)[3]:0);}
    }
    capture.append(linear);
    QFile file(qEnvironmentVariable("DRAWVERSE_G2_REPORT_DIR")+"/"+name+".g4linear");
    return file.open(QIODevice::WriteOnly) && file.write(capture)==capture.size();
}
bool writeGroupCapture(const CompositionPacket &packet,const QByteArray &linear,const QString &name){
    if(linear.size()!=96*64*16 || packet.operations.isEmpty())return false;
    QByteArray capture("G4G1",4);const auto u32=[&](quint32 v){v=qToLittleEndian(v);capture.append(reinterpret_cast<const char*>(&v),4);};
    const auto f32=[&](float v){quint32 bits;std::memcpy(&bits,&v,4);u32(bits);};
    u32(96);u32(64);u32(quint32(packet.nodes.size()));u32(quint32(packet.operations.size()));u32(quint32(packet.surfaceCount));u32(quint32(packet.outputSurface));
    for(const auto &node:packet.nodes){
        u32(node.kind);u32(quint32(node.reserved));u32(node.mask_index);u32(node.visible);f32(node.opacity);f32(node.fill);
        for(int y=0;y<64;++y)for(int x=0;x<96;++x)for(float c:sample(packet,node,x,y))f32(c);
    }
    for(const auto &op:packet.operations){u32(op.kind);u32(op.node_index);u32(op.output);u32(op.source);u32(op.backdrop);}
    capture.append(linear);QFile file(qEnvironmentVariable("DRAWVERSE_G2_REPORT_DIR")+"/group-"+name+".g4group");
    return file.open(QIODevice::WriteOnly) && file.write(capture)==capture.size();
}
QSize requestedPixels(const CanvasItem &canvas,const QQuickWindow &window){
    const auto region=canvas.prefetchedDocumentRect();
    return {qCeil(region.width()*canvas.zoom()*window.devicePixelRatio()),qCeil(region.height()*canvas.zoom()*window.devicePixelRatio())};
}
}
class GpuCompositionTests final : public QObject {
    Q_OBJECT
private slots:
    void initTestCase(){initializeDrawVerseUiResources();qputenv("DRAWVERSE_GPU_COMPOSITION","1");qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");}
    void moveAutoSelectPersistence(){
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        const auto path=temp.filePath("tools.ini");
        for(bool value:{false,true,false}){
            PaintCoreClient client(nullptr,path);
            QCOMPARE(client.moveAutoSelect(),!value);
            QVERIFY(client.setProperty("moveAutoSelect",value));
        }
    }
    void openPsdTiming(){
        const auto path=qEnvironmentVariable("DV_OPEN_PSD");
        if(path.isEmpty())QSKIP("Set DV_OPEN_PSD for the PSD opening benchmark");
        qunsetenv("DRAWVERSE_CPU_DISPLAY_REFERENCE");
        auto restore=qScopeGuard([]{qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");});
        QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        QQuickWindow window;
        window.resize(1600,900);
        auto *canvas=new CanvasItem(window.contentItem());
        auto observer=std::make_shared<CanvasPresentationObservation>();
        canvas->observePresentation(observer);
        auto comparison=std::make_shared<CompositionReadback>();
        if(qEnvironmentVariableIsSet("DV_COMPARE"))canvas->observeCompositionReadback(comparison);
        canvas->setSize({1600,900});
        canvas->setClient(&client);
        window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        const auto url=QUrl::fromLocalFile(path);
        QElapsedTimer clock;
        clock.start();
        QVERIFY(client.openDocument(url));
        QTRY_VERIFY_WITH_TIMEOUT(client.documentUrl()==url && !client.fileBusy(),90000);
        qInfo()<<"document ready ms"<<clock.elapsed();
        QTRY_VERIFY_WITH_TIMEOUT(observer->snapshot().identity.valid && observer->snapshot().identity.generation==client.generation() && !client.layerEditBusy(),30000);
        qInfo()<<"canvas adopted ms"<<clock.elapsed()<<"composition"<<observer->snapshot().identity.composition;
        QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);
        window.update();
        QVERIFY(swapped.wait(30000));
        qInfo()<<"frame swapped ms"<<clock.elapsed();
        if(qEnvironmentVariableIsSet("DV_IO")){
            QTemporaryDir folder;
            QVERIFY(folder.isValid());
            const auto count=client.layers().size();
            for(int format:{5,7}){
                const auto file=folder.filePath(format==5?"copy.dvs":"copy.psd");
                QSignalSpy done(&client,&PaintCoreClient::fileFinished);
                clock.restart();
                QVERIFY(client.saveDocument(QUrl::fromLocalFile(file),format));
                QTRY_VERIFY_WITH_TIMEOUT(done.count(),180000);
                QVERIFY(done.first().first().toBool());
                qInfo()<<"export"<<format<<clock.elapsed()<<QFileInfo(file).size();
            }
            if(!qEnvironmentVariableIsSet("DV_REOPEN"))return;
            for(const auto &name:{"copy.dvs","copy.psd"}){
                QSignalSpy done(&client,&PaintCoreClient::fileFinished);
                clock.restart();
                QVERIFY(client.openDocument(QUrl::fromLocalFile(folder.filePath(name))));
                QTRY_VERIFY_WITH_TIMEOUT(done.count(),120000);
                QVERIFY2(done.first().first().toBool(),qPrintable(client.lastError()));
                QTRY_COMPARE(client.layers().size(),count);
                qInfo()<<"reopen"<<name<<clock.elapsed()<<count;
            }
            return;
        }
        if(qEnvironmentVariableIsSet("DV_ROUNDTRIP")){
            const double fit=canvas->zoom();
            QImage reference;
            for(int cycle=0;cycle<4;++cycle){
                if(cycle){
                    for(double zoom:{1.,5.,15.,7.,2.,.5}){
                        canvas->zoomBy(zoom/canvas->zoom());
                        QTRY_VERIFY(std::abs(canvas->zoom()-zoom)<1e-10);
                        QTest::qWait(40);
                    }
                    canvas->zoomBy(fit/canvas->zoom());
                }
                QTRY_VERIFY_WITH_TIMEOUT(std::abs(observer->snapshot().identity.zoom-fit)<1e-10,10000);
                QTRY_VERIFY_WITH_TIMEOUT(observer->snapshot().identity.composition || (client.frameRegion()==canvas->prefetchedDocumentRect() &&
                    client.frame().size()==requestedPixels(*canvas,window)),15000);
                QTest::qWait(80);
                const auto current=window.grabWindow();
                QVERIFY(!current.isNull());
                if(!cycle)reference=current;
                const auto packet=client.compositionPacket();
                qInfo()<<"cycle"<<cycle<<fit<<client.layers().size()<<observer->snapshot().identity.composition
                       <<(packet?packet->pixels:QSize())<<(packet?packet->lod:-1)<<client.compositionFallback()
                       <<canvas->compositionStatistics()["passes"]<<"identical"<<(reference==current);
                QCOMPARE(current.size(),reference.size());
                // Fractional viewport positions can round a channel by one level.
                const auto expected=reference.convertToFormat(QImage::Format_RGBA8888);
                const auto actual=current.convertToFormat(QImage::Format_RGBA8888);
                int delta=0;
                for(int y=0;y<actual.height();++y){
                    const auto *a=expected.constScanLine(y),*b=actual.constScanLine(y);
                    for(int x=0;x<actual.width()*4;++x)delta=std::max(delta,std::abs(a[x]-b[x]));
                }
                qInfo()<<"maximum channel delta"<<delta;
                QVERIFY(delta<=1);
            }
            const auto id=client.activeLayer();
            client.addLayer("timing");
            QTRY_VERIFY_WITH_TIMEOUT(client.activeLayer()!=id && !client.layerEditBusy(),20000);
            const auto undo=client.undoDepth();
            client.setBrushRadius(32);
            QVERIFY(client.beginStroke({{3200,1300},1}));
            client.endStroke();
            QTRY_VERIFY_WITH_TIMEOUT(client.undoDepth()>undo,20000);
            QTRY_VERIFY_WITH_TIMEOUT(observer->snapshot().identity.revision>=client.revision(),30000);
            qInfo()<<"painted GPU"<<observer->snapshot().identity.composition<<client.compositionFallback();
            return;
        }
        if(qEnvironmentVariableIsSet("DV_PIXEL_CHECK")){
            for(double zoom:{2.,2.75,4.,6.,8.,13.043,15.}){
                canvas->zoomBy(zoom/canvas->zoom());
                QTRY_VERIFY(std::abs(observer->snapshot().identity.zoom-zoom)<0.00001);
                const auto frame=window.grabWindow();
                QVERIFY(!frame.isNull());
                const auto doc=observer->snapshot().identity.document;
                const auto scale=frame.width()/canvas->width();
                int interior=0,edges=0;
                for(int y=4;y<frame.height()-4;y+=7)
                    for(int x=4;x<frame.width()-4;x++){
                        if(frame.pixel(x,y)==frame.pixel(x-1,y))continue;
                        const auto u=(x/scale-doc.x())/zoom;
                        if(std::abs(u-std::round(u))*zoom*scale>(zoom==std::floor(zoom) && std::abs(doc.x()*scale-std::round(doc.x()*scale))<0.001 ? 0.65 : 1.01))++interior;
                        else ++edges;
                    }
                qInfo()<<"zoom"<<zoom<<"edges"<<edges<<"inside pixel changes"<<interior;
                QVERIFY(edges>0);
                QCOMPARE(interior,0);
            }
            return;
        }
        auto logStats=[&](const char *phase){
            const auto stats=canvas->compositionStatistics();

            qInfo()<<phase<<clock.restart()<<stats["uploadBytes"].toULongLong()/1048576<<stats["passes"].toInt()<<stats["textureBytes"].toULongLong()/1048576<<stats["failures"].toInt();
        };
        logStats("ready");
        if(qEnvironmentVariableIsSet("DV_TOOL_CHECK")){
            auto initial=client.compositionPacket();
            QVERIFY(initial);
            quint64 id=0;
            quint32 count=0;
            QSet<quint64> editable;
            for(const auto &row:client.layers()){
                const auto layer=row.toMap();
                if(!layer["locks"].toUInt() && layer["visible"].toBool() && !layer["group"].toBool())
                    editable.insert(layer["id"].toULongLong());
            }
            for(const auto &n:initial->nodes)
                if(n.kind==0 && n.visible && editable.contains(n.layer_id) && n.layer_id!=1 && n.tile_count>count){id=n.layer_id;count=n.tile_count;}
            qInfo()<<"tiles"<<initial->tiles.size()<<"target"<<id<<count<<"operations"<<initial->operations.size()<<"surfaces"<<initial->surfaceCount;
            for(int j=0;j<initial->operations.size();++j){
                const auto &op=initial->operations[j];
                if(qEnvironmentVariableIsSet("DV_OPS"))qInfo()<<"op"<<j<<op.kind<<op.output<<op.backdrop<<op.source<<op.reserved[1]<<initial->nodes[op.node_index].tile_count;
            }
            QVERIFY(id);
            client.selectLayer(id);
            QTRY_VERIFY_WITH_TIMEOUT(client.activeLayer()==id && !client.layerEditBusy(),15000);
            for(int tool=0;tool<4;++tool){
                const int kind=tool==0?0:3;
                if(tool<2){QVERIFY(client.beginAdjustment(kind));QTRY_VERIFY(!client.adjustmentBusy());}
                else if(tool==2){QVERIFY(client.beginTransform());QTRY_VERIFY_WITH_TIMEOUT(client.transformActive() && !client.transformBusy(),15000);}
                else {QVERIFY(client.beginLayerMove({36,28},false));}
                QTest::qWait(400);
                logStats("start");
                for(int i=1;i<=12;i++){
                    auto adopted=[&]{return canvas->compositionStatistics()["adoptions"].toULongLong();};
                    const auto before=adopted();
                    if(tool==0){
                        QVariantList curve{QVariantList{0.,0.},QVariantList{1.,1.-.05*i}},curves,modes;
                        for(int c=0;c<4;c++){curves.append(QVariant(curve));modes.append(QVariant(QVariantList{}));}
                        QVERIFY(client.updateAdjustmentControls(0,{{"neutral",false},{"curves",curves},{"modes",modes}}));
                    }else if(tool==1){QVERIFY(client.updateAdjustmentControls(3,{{"radius",i*4}}));}
                    else if(tool==2){
                        auto points=client.transformPoints();
                        QCOMPARE(points.size(),16);
                        const auto anchor=points.front().toPointF();
                        for(auto &v:points)v=anchor+(v.toPointF()-anchor)*.96;
                        QVERIFY(client.updateTransform(points,false,2));
                    }else client.updateLayerMove({10*i,5*i});
                    while(adopted()==before && clock.elapsed()<10000){
                        QCoreApplication::processEvents(QEventLoop::AllEvents,1);
                        QThread::yieldCurrentThread();
                    }
                    QVERIFY(adopted()>before);
                    logStats(tool==0?"curve":tool==1?"blur":tool==2?"transform":"move");
                }
                if(qEnvironmentVariableIsSet("DV_COMPARE")){
                    comparison->request(*client.compositionPacket());
                    window.update();
                    QTRY_VERIFY_WITH_TIMEOUT((window.update(),comparison->completed.load()==2),15000);
                    std::lock_guard lock(comparison->mutex);
                    QCOMPARE(comparison->linear.size(),qsizetype(client.documentWidth())*client.documentHeight()*16);
                    qInfo()<<"samples"<<tool<<QCryptographicHash::hash(comparison->linear,QCryptographicHash::Sha256).toHex()
                           <<QCryptographicHash::hash(comparison->display,QCryptographicHash::Sha256).toHex();
                }
                if(tool<2){QVERIFY(client.finishAdjustment(false));QTRY_VERIFY(!client.adjustmentActive());}
                else if(tool==2){
                    QTest::qWait(200);
                    const auto before=canvas->compositionStatistics()["adoptions"].toULongLong();
                    clock.restart();
                    for(int step=0;step<6;++step){
                        const auto epoch=observer->snapshot().epoch;
                        canvas->zoomAt(step<3?1.2:1./1.2,{800,450});
                        while(observer->snapshot().epoch==epoch && clock.elapsed()<3000)QTest::qWait(1);
                        QVERIFY(observer->snapshot().epoch!=epoch);
                        logStats("transform-zoom");
                    }
                    QTest::qWait(100);
                    QCOMPARE(canvas->compositionStatistics()["adoptions"].toULongLong(),before);
                    QVERIFY(client.finishTransform(false));QTRY_VERIFY(!client.transformActive());
                }
                else client.finishLayerMove({},false);
                QTest::qWait(300);
            }
            return;
        }
        const auto before=canvas->compositionStatistics()["uploadBytes"].toULongLong();
        for(int i=0;i<12;i++){
            const auto previous=observer->snapshot().epoch;
            if(i<6)canvas->panBy(17,11);else canvas->zoomAt(1.1,{800,450});
            QElapsedTimer step;
            step.start();
            while(observer->snapshot().epoch==previous && step.elapsed()<2000)QTest::qWait(1);
            QVERIFY(observer->snapshot().epoch!=previous);
            logStats(i<6?"pan":"zoom");
        }
        QTest::qWait(200);
        QCOMPARE(canvas->compositionStatistics()["uploadBytes"].toULongLong(),before);
        for(const auto &row:client.layers()){
            const auto layer=row.toMap();
            if(!layer["parent"].toULongLong() && layer["visible"].toBool() && !layer["group"].toBool()){
                const auto base=layer["id"].toULongLong();
                client.selectLayer(base);
                QTRY_VERIFY(client.activeLayer()==base && !client.layerEditBusy());
                break;
            }
        }
        const auto id=client.activeLayer();
        client.addLayer("timing");
        QTRY_VERIFY_WITH_TIMEOUT(client.activeLayer()!=id && !client.layerEditBusy(),20000);
        QTest::qWait(300);
        logStats("layer");
        client.setBrushRadius(32);
        const auto undo=client.undoDepth();
        QVERIFY(client.beginStroke({{2100,1000},1}));
        client.endStroke();
        QTRY_COMPARE_WITH_TIMEOUT(client.undoDepth(),undo+1,20000);
        QTRY_VERIFY_WITH_TIMEOUT(observer->snapshot().identity.revision==client.revision(),20000);
        window.update();
        QVERIFY(!window.grabWindow().isNull());
        logStats("stroke");
    }
    void replayWithoutCapture(){
        qunsetenv("DRAWVERSE_CPU_DISPLAY_REFERENCE");
        auto restore=qScopeGuard([]{qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");});
        QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.newDocument(384,256);
        QTRY_VERIFY(client.documentWidth()==384 && !client.layerEditBusy());
        QQuickWindow window;
        window.resize(384,256);
        auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({384,256});
        canvas->setClient(&client);
        window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        canvas->actualSize();
        QTRY_VERIFY(client.compositionPacket());
        auto *r=static_cast<Replay*>(client.replay());
        r->setRecording(true);
        QTRY_VERIFY(r->gpuMode());
        QTRY_COMPARE(r->count(),1);
        client.setBrushColor(Qt::red);
        client.setBrushRadius(48);
        const auto undo=client.undoDepth();
        QVERIFY(client.beginStroke({{192,128},1}));
        client.endStroke();
        QTRY_COMPARE(client.undoDepth(),undo+1);
        QTRY_VERIFY(r->count()>1 && r->packetAt(r->count()-1)->info.key.revision==client.revision());
        r->setRecording(false);
        QVERIFY(!r->frameAt(0).isValid());
        auto *player=new ReplayItem(window.contentItem());
        player->setSize({384,256});
        player->setRecorder(r);
        player->setZ(10);
        QSignalSpy failures(player,&ReplayItem::unavailable);
        auto center=[&]{
            auto image=window.grabWindow();
            return image.pixelColor(image.width()/2,image.height()/2);
        };
        QTRY_VERIFY(center().green()>240);
        player->setIndex(r->count()-1);
        QTRY_VERIFY(center().green()<160 && center().red()>200);
        player->setIndex(0);
        QTRY_VERIFY(center().green()>240);
        QCOMPARE(failures.size(),0);
        const auto url=QUrl::fromLocalFile(temp.filePath("gpu.dvs"));
        const int total=r->count();
        QVERIFY(client.saveDocument(url));
        QTRY_COMPARE(client.documentUrl(),url);
        QVERIFY(client.openDocument(url));
        QTRY_VERIFY(!client.fileBusy());
        QCOMPARE(r->cached(),total);
        auto last=QImage(r->frameAt(total-1).toLocalFile());
        QVERIFY(!last.isNull());
        QVERIFY(last.pixelColor(last.width()/2,last.height()/2).green()<160);
        r->clear();
        QTRY_VERIFY(!r->busy());
        QCOMPARE(r->count(),0);
        QTRY_VERIFY(client.compositionPacket());
        {
            // Force an oversized first snapshot without allocating a huge image.
            const auto old=CompositionBudget::memoryBytes.exchange(1);
            auto restoreBudget=qScopeGuard([old]{CompositionBudget::memoryBytes.store(old);});
            r->setRecording(true);
        }
        QVERIFY(!r->gpuMode());
        QVERIFY(!r->compatibility());
        QTRY_VERIFY(r->cached()>0);
        QVERIFY(!r->gpuMode());
        QVERIFY(r->error().isEmpty());
        r->setRecording(false);
    }
    void residentInk_data(){
        QTest::addColumn<bool>("white");
        QTest::addColumn<bool>("pressure");
        QTest::newRow("white")<<true<<false;
        QTest::newRow("transparent")<<false<<false;
        QTest::newRow("pressure")<<false<<true;
        QTest::newRow("pressureWhite")<<true<<true;
        QTest::newRow("pressureOverPaint")<<false<<true;
        QTest::newRow("eraseWhite")<<true<<true;
        QTest::newRow("eraseOverPaint")<<false<<true;
        QTest::newRow("softCore")<<false<<true;
        QTest::newRow("longPressure")<<true<<true;
        QTest::newRow("textureCoat")<<false<<true;
        QTest::newRow("textureErase")<<false<<true;
    }
    void residentInk(){
        QFETCH(bool,white);
        QFETCH(bool,pressure);
        qunsetenv("DRAWVERSE_CPU_DISPLAY_REFERENCE");
        qputenv("DV_VERIFY_GPU_INK","1");
        auto restore=qScopeGuard([]{qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");qunsetenv("DV_VERIFY_GPU_INK");});
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        if(white)client.newDocument(384,256);else client.newTransparentDocument(384,256);
        QTRY_VERIFY(client.documentWidth()==384 && !client.layerEditBusy());
        QQuickWindow window;window.resize(512,384);
        auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({512,384});
        const auto readback=std::make_shared<CompositionReadback>();canvas->observeCompositionReadback(readback);
        canvas->setClient(&client);window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));
        canvas->actualSize();
        const QByteArray tag=QTest::currentDataTag();
        client.setEraser(tag=="eraseWhite");
        client.setBrushRadius(1000);client.setBrushSpacing(.14);
        client.brushLibrary()->setHardness(tag=="softCore"?.15:0);
        if(tag=="softCore")client.setBrushOpacity(.65);
        client.brushLibrary()->setPressureSize(false);
        client.brushLibrary()->setPressureOpacity(pressure);
        client.brushLibrary()->setPressureFlow(pressure);
        client.inspectCompute();
        QTRY_VERIFY_WITH_TIMEOUT(!client.computeDevice().isEmpty() && !client.computeBusy(),10000);
        QTRY_VERIFY(client.compositionPacket());
        CompositionPacketPtr activeInk;
        const bool overPaint=tag=="pressureOverPaint" || tag=="eraseOverPaint" || tag.startsWith("texture");
        for(auto color:{QColor("#1976bc"),QColor("#eb7930")}){
            const bool textured=tag.startsWith("texture") && color==QColor("#eb7930");
            if(textured){
                if(tag=="textureErase")client.setEraser(true);
                QImage image(32,32,QImage::Format_RGBA8888);
                for(int y=0;y<32;++y)for(int x=0;x<32;++x)
                    image.setPixelColor(x,y,QColor(15,30,50,80+(x*7+y*13)%176));
                auto path=temp.filePath("grain.png");
                QVERIFY(image.save(path));
                QSignalSpy finished(&client,&PaintCoreClient::brushFileFinished);
                QVERIFY(client.importBrushTip(QUrl::fromLocalFile(path),1));
                QTRY_COMPARE(finished.size(),1);
                QVERIFY(finished.first()[0].toBool());
                auto *lib=client.brushLibrary();
                QVERIFY(lib->setTextureResource(lib->selectedId(),lib->maskResource()));
                auto texture=lib->texture();
                texture["enabled"]=true;
                texture["scale"]=1.;
                QVERIFY(lib->setTexture(texture));
                client.setBrushRadius(1000);
                client.setBrushSpacing(.06);
                lib->setPressureSize(false);
                lib->setPressureOpacity(true);
                lib->setPressureFlow(true);
            }
            if(tag=="eraseOverPaint" && color==QColor("#eb7930")){
                client.setEraser(true);
                client.setBrushRadius(1000);
                client.brushLibrary()->setHardness(.15);
                client.brushLibrary()->setPressureSize(false);
                client.brushLibrary()->setPressureOpacity(true);
                client.brushLibrary()->setPressureFlow(true);
                client.setBrushOpacity(.7);
            }
            client.setBrushColor(color);
            const auto depth=client.undoDepth();
            InputSample point;point.position={20,83};point.pressure=1;point.tool=PAINT_TOOL_MOUSE;
            if(pressure){point.tool=PAINT_TOOL_PEN;point.capabilities=PAINT_INPUT_PRESSURE;point.pressure=.35f;}
            const auto stat=textured?"materialTiles":"pressureTiles";
            const auto priorTiles=canvas->compositionStatistics()[stat].toULongLong();
            QVERIFY(client.beginStroke(point));
            if(pressure){
                if(!textured)QTRY_VERIFY_WITH_TIMEOUT(canvas->compositionStatistics()[stat].toULongLong()>priorTiles,5000);
                point.position={180,112};point.timestamp=40000000;point.pressure=.95f;
                client.strokeTo(point);point.pressure=.2f;
            }
            if(textured){
                // The mirror starts with an empty atlas. Capture a complete
                // log before the rolling 64-dab window evicts its first dab.
                if(qEnvironmentVariableIsSet("DV_TEST_SHARED_INK")){
                    QTRY_VERIFY_WITH_TIMEOUT(canvas->compositionStatistics()[stat].toULongLong()>priorTiles,5000);
                    activeInk=client.compositionPacket();
                }
                for(int i=0;i<12;++i){
                    point.position={i%2?20.:360.,i%2?18.:235.};
                    point.timestamp+=40000000;
                    point.pressure=.3f+.65f*i/12;
                    client.strokeTo(point);
                    QTest::qWait(20);
                }
                QTRY_VERIFY_WITH_TIMEOUT(canvas->compositionStatistics()["materialTiles"].toULongLong()>24,5000);
            }
            if(tag=="longPressure"){
                quint64 priorLong=0;
                for(int i=0;i<96;++i){
                    if(i==80)priorLong=canvas->compositionStatistics()["pressureContinued"].toULongLong();
                    point.position={i%2?20.:360.,i%2?18.:235.};
                    point.timestamp+=40000000;
                    point.pressure=.2f+.75f*i/96;
                    client.strokeTo(point);
                    QTest::qWait(15);
                }
                QTRY_VERIFY(canvas->compositionStatistics()["pressureContinued"].toULongLong()>priorLong);
            }
            point.position={360,128};point.timestamp+=40000000;
            client.strokeTo(point);client.endStroke();
            QTRY_COMPARE(client.undoDepth(),depth+1);
            QTRY_VERIFY_WITH_TIMEOUT(client.compositionPacket() && client.compositionPacket()->info.key.revision==client.revision() &&
                canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision(),10000);
            if(pressure && !overPaint)break;
        }
        const auto packet=client.compositionPacket();
        for(auto &tile:packet->data)QCOMPARE(tile->bytes.size(),65536);
        QVERIFY(!packet->data.empty());
        if(!tag.startsWith("texture"))QVERIFY(!packet->data.front()->dabs.empty());
        if(tag=="longPressure")QCOMPARE(packet->data.front()->dabs.size(),64);
        QVERIFY(canvas->compositionStatistics()[pressure?"pressureTiles":"replayTiles"].toULongLong()>0);
        QVERIFY(canvas->compositionStatistics()[pressure?"pressureContinued":"continuedTiles"].toULongLong()>0);
        readback->request(*packet);window.update();
        QTRY_VERIFY_WITH_TIMEOUT((window.update(),readback->completed.load()==2),10000);
        if(tag.startsWith("texture") && qEnvironmentVariableIsSet("DV_TEST_SHARED_INK")){
            // A second render device consumes the same immutable stroke packet.
            // Avoid attaching a second interactive viewport to the document.
            struct Mirror final : QQuickItem {
                CompositionPacketPtr source;
                std::shared_ptr<CompositionCounters> stats=std::make_shared<CompositionCounters>();
                Mirror(QQuickItem *parent,CompositionPacketPtr p):QQuickItem(parent),source(std::move(p)){
                    setSize({384,256});
                    setFlag(ItemHasContents,true);
                    stats->readback=std::make_shared<CompositionReadback>();
                    stats->readback->request(*source);
                }
                QSGNode *updatePaintNode(QSGNode *old,UpdatePaintNodeData *) override {
                    if(old)return old;
                    auto *node=CompositionNode::create(window(),source,stats,[](QString,CompositionPacketPtr){},[](CompositionPacketPtr){});
                    if(node)node->setRect(boundingRect());
                    return node;
                }
            };
            QQuickWindow second;second.resize(384,256);
            QVERIFY(activeInk && !activeInk->data.empty());
            auto *mirror=new Mirror(second.contentItem(),activeInk);
            second.show();QVERIFY(QTest::qWaitForWindowExposed(&second));
            auto result=mirror->stats->readback;
            QTRY_VERIFY_WITH_TIMEOUT((second.update(),result->completed.load()==2),10000);
            auto uploads=canvas->compositionStatistics()["nativeInkUploads"].toULongLong();
            qInfo()<<"D3D11 immutable ink, uploads/imports/reuses"<<uploads
                   <<mirror->stats->nativeInkImports.load()<<mirror->stats->nativeInkReuses.load()
                   <<"mirror uploads/material tiles"<<mirror->stats->nativeInkUploads.load()<<mirror->stats->materialTiles.load();
            if(qEnvironmentVariableIsSet("DV_REQUIRE_SHARED_INK")){
                QVERIFY(uploads>0);
                QVERIFY(mirror->stats->nativeInkImports.load()+mirror->stats->nativeInkReuses.load()>0);
            }
            std::lock_guard lock(result->mutex);
            QCOMPARE(result->linear.size(),384*256*16);
            for(int y=0;y<256;++y)for(int x=0;x<384;++x){
                Pixel actual{};std::memcpy(actual.data(),result->linear.constData()+(y*384+x)*16,16);
                auto expected=reference(*activeInk,x,y);
                for(int c=0;c<4;++c)QVERIFY(std::abs(actual[c]-expected[c])<2e-5);
            }
        }
        std::lock_guard lock(readback->mutex);
        QCOMPARE(readback->linear.size(),384*256*16);
        for(int y=0;y<256;++y)for(int x=0;x<384;++x){
            Pixel actual{};std::memcpy(actual.data(),readback->linear.constData()+(y*384+x)*16,16);
            auto expected=reference(*packet,x,y);
            for(int c=0;c<4;++c)QVERIFY(std::abs(actual[c]-expected[c])<2e-5);
        }
    }
    void documentPixels_data(){
        QTest::addColumn<bool>("white");QTest::addColumn<bool>("mask");QTest::addColumn<double>("zoom");QTest::addColumn<int>("lod");QTest::addColumn<int>("side");
        QTest::newRow("transparent-normal")<<false<<false<<1.<<0<<130;
        QTest::newRow("white-mask-offset")<<true<<true<<1.<<0<<130;
        QTest::newRow("transparent-mask-lod1")<<false<<true<<.5<<1<<130;
        QTest::newRow("white-mask-lod2")<<true<<true<<.25<<2<<130;
        QTest::newRow("partial-edge-lod6")<<true<<true<<.02<<6<<130;
        QTest::newRow("paged-9000-mask-lod3")<<true<<true<<.1<<3<<9000;
        QTest::newRow("dense-1024-mask-lod2")<<true<<true<<.25<<2<<1024;
    }
    void documentPixels(){
        QFETCH(bool,white);QFETCH(bool,mask);QFETCH(double,zoom);QFETCH(int,lod);QFETCH(int,side);
        const int height=side==130?90:side==9000?64:side;
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        if(white)client.newDocument(side,height);else client.newTransparentDocument(side,height);
        QTRY_VERIFY(client.ready() && client.documentWidth()==side && !client.layerEditBusy());
        if(white){
            client.activateEraser();client.setBrushRadius(6);InputSample erase;erase.position={105,side==9000?32.:75.};
            const auto undo=client.undoDepth();QVERIFY(client.beginStroke(erase));client.endStroke();QTRY_COMPARE(client.undoDepth(),undo+1);client.activateBrush();
        }
        client.addLayer("G2 raster");QTRY_VERIFY(!client.layerEditBusy() && client.layers().size()==2);
        const auto raster=client.activeLayer();client.setBrushRadius(side==130?21:400);client.setBrushOpacity(.6);client.setBrushColor(QColor("#dd217e"));
        const auto beforeStroke=client.undoDepth();InputSample point;point.position=side==130?QPointF(36,28):(side==9000?QPointF(1024,32):QPointF(512,512));QVERIFY(client.beginStroke(point));if(side==9000)client.strokeTo({{8990,32},1});client.endStroke();
        QTRY_COMPARE(client.undoDepth(),beforeStroke+1);
        const auto first=client.revision();QVERIFY(client.setLayerFill(raster,.7));QTRY_VERIFY(client.revision()>first && !client.layerEditBusy());
        const auto beforeOffset=client.revision();QVERIFY(client.moveLayer(raster,-7,3));QTRY_VERIFY(client.revision()>beforeOffset && !client.layerEditBusy());
        if(mask){
            QVERIFY(client.addMask(raster));QTRY_VERIFY(!client.layerEditBusy() && client.activeLayer()!=raster);
            client.setBrushColor(Qt::black);client.setBrushOpacity(.7);client.setBrushRadius(side==130?21:200);
            const auto undo=client.undoDepth();QVERIFY(client.beginStroke(point));client.endStroke();QTRY_COMPARE(client.undoDepth(),undo+1);
            const auto revision=client.revision();client.setLayerProperties(client.activeLayer(),true,.45);QTRY_VERIFY(client.revision()>revision);
        }
        const auto revision=client.revision();const auto undo=client.undoDepth();
        QQuickWindow window;window.resize(512,384);window.setColor(Qt::black);
        auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({512,384});
        const auto readback=std::make_shared<CompositionReadback>();canvas->observeCompositionReadback(readback);
        canvas->setClient(&client);window.show();window.requestActivate();QVERIFY(QTest::qWaitForWindowActive(&window));canvas->actualSize();
        const auto targetZoom=zoom/window.devicePixelRatio();
        const auto retainZoom=qScopeGuard([&]{save("zoom-"+QString::fromLatin1(QTest::currentDataTag()),{{"target",targetZoom},{"actual",canvas->zoom()},{"active",window.isActive()}});});
        if(targetZoom!=1){canvas->zoomBy(targetZoom);QTRY_VERIFY(qAbs(canvas->zoom()-targetZoom)<1e-9);}
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        if(software){
            QTRY_VERIFY(client.frameRevision()==revision);QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),0);
            QCOMPARE(client.undoDepth(),undo);save(QString::fromLatin1(QTest::currentDataTag()),{{"passed",true},{"cpu_fallback",true}});return;
        }
        QCOMPARE(window.rendererInterface()->graphicsApi(),QSGRendererInterface::Direct3D11);
        QTRY_VERIFY_WITH_TIMEOUT(canvas->compositionStatistics()["nodeRevision"].toULongLong()==revision,15000);
        QVERIFY2(client.compositionPacket(),qPrintable(client.compositionFallback()));
        QTRY_COMPARE_WITH_TIMEOUT(client.compositionPacket()?client.compositionPacket()->lod:-1,lod,15000);
        QTRY_VERIFY_WITH_TIMEOUT(client.compositionPacket() && client.compositionPacket()->region==canvas->prefetchedDocumentRect() && client.compositionPacket()->pixels==requestedPixels(*canvas,window),15000);
        QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["nodeRequest"].toULongLong(),client.compositionPacket()->info.key.request_id,15000);
        const auto packet=client.compositionPacket();QCOMPARE(packet->lod,lod);
        // Linear readback is independent of view/LOD: this immutable document
        // stays unchanged while navigation settles.
        readback->request(*packet);window.update();
        QTRY_VERIFY_WITH_TIMEOUT((window.update(),readback->completed.load()==2),10000);
        double linearError=0;
        {std::lock_guard lock(readback->mutex);
            QCOMPARE(readback->linear.size(),side*height*16);
            for(int y=0;y<height;++y)for(int x=0;x<side;++x){
                Pixel actual{};std::memcpy(actual.data(),readback->linear.constData()+(y*side+x)*16,16);
                const auto expected=reference(*packet,x,y);
                for(int c=0;c<4;++c){QVERIFY(std::isfinite(actual[c]));linearError=std::max(linearError,double(std::abs(actual[c]-expected[c])));}
            }
        }
        QVERIFY2(linearError<=2e-5,qPrintable(QString::number(linearError,'g',12)));
        QTRY_VERIFY(client.frameRevision()==revision && client.frameRegion()==packet->region && client.frame().size()==packet->pixels);
        // Readback is test-only. A normal renderer never creates a QImage from it.
        // The settled display is independently checked against the real CPU window.
        QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());
        const auto gpu=window.grabWindow();const auto report=canvas->compositionStatistics();
        qputenv("DRAWVERSE_GPU_COMPOSITION","0");emit client.frameChanged();
        swapped.clear();window.update();QTRY_VERIFY(!swapped.isEmpty());const auto cpu=window.grabWindow();
        const int windowError=difference(gpu,cpu);QVERIFY2(windowError<=1,qPrintable(QString::number(windowError)));
        QCOMPARE(client.revision(),revision);QCOMPARE(client.undoDepth(),undo);
        QVERIFY(report["textureBytes"].toULongLong()<=256ull*1024*1024);
        QJsonObject data=QJsonObject::fromVariantMap(report);data["passed"]=true;data["linear_error"]=linearError;data["window_error"]=windowError;
        data["lod"]=lod;data["dpr"]=window.devicePixelRatio();data["api"]=int(window.rendererInterface()->graphicsApi());data["test_readbacks"]=2;data["normal_readbacks"]=0;
        save(QString::fromLatin1(QTest::currentDataTag()),data);
        const auto dir=qEnvironmentVariable("DRAWVERSE_G2_REPORT_DIR");if(!dir.isEmpty()){gpu.save(dir+"/"+QTest::currentDataTag()+"-gpu.png");cpu.save(dir+"/"+QTest::currentDataTag()+"-cpu.png");}
    }
    void busyCompositionKeepsGpuAndRetriesSameRevision_data(){
        QTest::addColumn<QByteArray>("failure");
        QTest::newRow("request")<<QByteArray("busy");
        QTest::newRow("read")<<QByteArray("busy-read");
    }
    void busyCompositionKeepsGpuAndRetriesSameRevision(){
        QFETCH(QByteArray,failure);
        QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready());client.newDocument(256,192);
        QTRY_VERIFY(client.ready() && client.documentWidth()==256);
        QQuickWindow window;window.resize(512,384);auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({512,384});canvas->setClient(&client);window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("D3D11 required");
        QTRY_VERIFY(client.compositionPacket());QTRY_VERIFY(canvas->compositionStatistics()["nodeRequest"].toULongLong()>0);
        const auto revision=client.revision();const auto original=client.compositionPacket();
        const auto restore=qScopeGuard([]{qunsetenv("DRAWVERSE_COMPOSITION_FAIL");});
        qputenv("DRAWVERSE_COMPOSITION_FAIL",failure);canvas->zoomBy(1.2);
        QTest::qWait(350);
        // Viewport navigation may locally reproject this immutable source while
        // transport is BUSY. The source request and pixels must remain intact.
        QVERIFY(client.compositionPacket());
        QCOMPARE(client.compositionPacket()->info.key.request_id,original->info.key.request_id);
        QCOMPARE(client.compositionPacket()->info.key.revision,original->info.key.revision);
        QCOMPARE(client.compositionPacket()->data,original->data);
        QVERIFY2(client.compositionFallback().isEmpty(),qPrintable(client.compositionFallback()));
        qunsetenv("DRAWVERSE_COMPOSITION_FAIL");
        QTRY_VERIFY(client.compositionPacket() && client.compositionPacket()->info.key.request_id>original->info.key.request_id);
        QCOMPARE(client.revision(),revision);
        QTRY_VERIFY(client.compositionPacket()->pixels==requestedPixels(*canvas,window));
        QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void liveFilterLayers(){
        QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.newDocument(256,256);
        QTRY_VERIFY(client.documentWidth()==256 && !client.layerEditBusy());
        QQuickWindow window;window.resize(384,384);window.setColor(Qt::black);
        auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({384,384});canvas->setClient(&client);window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        if(window.rendererInterface()->graphicsApi()!=QSGRendererInterface::Direct3D11)QSKIP("D3D11 required");
        QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["adoptions"].toULongLong()>0);
        auto center=[&](){const auto img=window.grabWindow();return img.pixelColor(img.width()/2,img.height()/2);};
        const auto base=client.activeLayer();
        QVariantMap red{{"tones",QVariantList{0,0,0,0,0,0,0,-100,-100}},{"preserve",false}};
        QVERIFY(client.createFilterLayer(base,11,"balance",red));
        QTRY_VERIFY(!client.layerEditBusy() && client.layers().size()==3);
        const auto id=client.activeLayer();
        QVERIFY(id!=base);
        QTRY_VERIFY2(client.compositionPacket() && client.compositionPacket()->filters.contains(id),qPrintable(client.compositionFallback()));
        QTRY_VERIFY(center().red()>240 && center().green()<90);
        QVERIFY(client.beginFilterEdit(id));
        QVERIFY(client.adjustmentGpuPreview());
        auto green=red;green["tones"]=QVariantList{0,0,0,0,0,0,-100,0,-100};
        QVERIFY(client.updateAdjustmentControls(11,green));
        QTRY_VERIFY(center().green()>240 && center().red()<90);
        QVERIFY(client.finishAdjustment(false));
        QTRY_VERIFY(center().red()>240 && center().green()<90);
        QVERIFY(client.beginFilterEdit(id));
        QVERIFY(client.updateAdjustmentControls(11,green));
        QVERIFY(client.finishAdjustment(true));
        QTRY_VERIFY(!client.layerEditBusy() && !client.adjustmentActive());
        QTRY_VERIFY(center().green()>240 && center().red()<90);
        QVERIFY(client.createFilterLayer(0,12,"gray",{{"tones",QVariantList{51,92,75,83,32,58}}}));
        QTRY_VERIFY(!client.layerEditBusy() && client.layers().size()==5);
        QTRY_VERIFY(client.compositionPacket() && client.compositionPacket()->filters.size()==2);
        QTRY_VERIFY(std::abs(center().red()-center().green())<=1 && center().red()>100 && center().red()<240);
    }
    void toneAdjustmentGpu(){
        QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.newDocument(256,256);
        QTRY_VERIFY(client.documentWidth()==256 && !client.layerEditBusy());
        QQuickWindow window;window.resize(384,384);
        auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({384,384});canvas->setClient(&client);window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        if(window.rendererInterface()->graphicsApi()!=QSGRendererInterface::Direct3D11)QSKIP("D3D11 required");
        QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["adoptions"].toULongLong()>0);
        auto center=[&](){const auto img=window.grabWindow();return img.pixelColor(img.width()/2,img.height()/2);};
        QQmlEngine engine;
        engine.rootContext()->setContextProperty("PaintClient",&client);
        QQmlComponent component(&engine,QUrl("qrc:/qml/tools/AdjustmentWindow.qml"));
        QScopedPointer<QObject> popup(component.create());
        QVERIFY2(popup,qPrintable(component.errorString()));
        for(int kind:{11,12}){
            QVERIFY(client.beginAdjustment(kind));
            QTRY_VERIFY(!client.adjustmentBusy());
            QVariantList values=kind==11?QVariantList{0,0,0,0,0,0,0,-100,-100}:QVariantList{51,92,75,83,32,58};
            QVERIFY(client.updateAdjustmentControls(kind,{{"tones",values}}));
            QVERIFY(client.compositionPacket() && client.compositionPacket()->adjustment);
            QTRY_VERIFY(kind==11?center().green()<100:std::abs(center().red()-center().green())<=1);
            const auto preview=center();
            QVERIFY(client.finishAdjustment(true));
            QTRY_VERIFY(!client.adjustmentActive() && !client.layerEditBusy());
            QTRY_VERIFY(client.compositionPacket() && !client.compositionPacket()->preview);
            const auto applied=center();
            QVERIFY(std::abs(applied.red()-preview.red())<=1 && std::abs(applied.green()-preview.green())<=1);
        }
        for(int kind:{11,12}){
            QVariant k=kind;
            QVERIFY(QMetaObject::invokeMethod(popup.data(),"openFor",Q_ARG(QVariant,k)));
            QTRY_VERIFY(popup->property("visible").toBool() && !client.adjustmentBusy());
            QTest::qWait(100);
            auto *body=popup->findChild<QQuickItem*>("adjustmentBody");
            QVERIFY(body);
            QVERIFY(body->y()+body->height()<=popup->property("height").toDouble()-40);
            if(kind==12){
                auto manage=[&](QString action){QVariant arg=action;return QMetaObject::invokeMethod(popup.data(),"manage",Q_ARG(QVariant,arg));};
                QVERIFY(manage("delete"));
                QVERIFY(!popup->property("managing").toBool());
                auto *field=popup->findChild<QObject*>("bwPresetName");
                QVERIFY(field);
                for(const QString action:{QString("add"),QString("rename"),QString("delete")}){
                    QVERIFY(manage(action));
                    QVERIFY(popup->property("managing").toBool());
                    if(action!="delete")QVERIFY(field->setProperty("text",action));
                    QVERIFY(QMetaObject::invokeMethod(popup.data(),"savePreset"));
                    QVERIFY(QMetaObject::invokeMethod(popup.data(),"loadPresets"));
                    if(action=="delete")QCOMPARE(client.blackWhitePresets(),QString("[]"));
                    else QVERIFY(client.blackWhitePresets().contains(action));
                }
            }
            QVERIFY(popup->setProperty("ending",3));
            QVERIFY(QMetaObject::invokeMethod(popup.data(),"process"));
            QTRY_VERIFY(!client.adjustmentActive() && !popup->property("visible").toBool());
        }
    }
    void advancedBlendingGpu(){
        QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.newDocument(256,256);
        QTRY_VERIFY(client.documentWidth()==256 && !client.layerEditBusy());
        QQuickWindow window;
        window.resize(384,384);
        window.setColor(Qt::black);
        auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({384,384});canvas->setClient(&client);window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        if(window.rendererInterface()->graphicsApi()!=QSGRendererInterface::Direct3D11)QSKIP("D3D11 required");
        QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["adoptions"].toULongLong()>0);
        auto center=[&](){const auto img=window.grabWindow();return img.pixelColor(img.width()/2,img.height()/2);};
        QTRY_COMPARE(center(),QColor(Qt::white));
        const auto id=client.activeLayer();
        QVariantList words{1,0,0,0,0,0,0,0,0};
        QVERIFY(client.configureBlending(id,0,1,1,words,true));
        QVERIFY(client.compositionPacket() && client.compositionPacket()->preview);
        QTRY_COMPARE(center(),QColor(Qt::cyan));
        client.clearLayerBlendPreview();
        QTRY_COMPARE(center(),QColor(Qt::white));
        words[0]=2;
        QVERIFY(client.configureBlending(id,0,1,1,words,false));
        QTRY_VERIFY(!client.layerEditBusy() && client.compositionPacket() && !client.compositionPacket()->ranges.isEmpty());
        QTRY_COMPARE(center(),QColor(Qt::magenta));
        client.undo();
        QTRY_COMPARE(center(),QColor(Qt::white));
        QTRY_VERIFY(!client.layerEditBusy());
        QVERIFY(client.groupLayer(id,"inner"));
        QTRY_VERIFY(!client.layerEditBusy() && client.activeLayer()!=id);
        const auto inner=client.activeLayer();
        QVERIFY(client.groupLayer(inner,"outer"));
        QTRY_VERIFY(!client.layerEditBusy() && client.activeLayer()!=inner);
        QVERIFY(client.setLayerBlend(inner,0));
        QTRY_VERIFY(!client.layerEditBusy() && client.compositionPacket() && client.compositionPacket()->info.key.revision==client.revision());
        words[0]=1;
        QVERIFY(client.configureBlending(inner,27,1,1,words,true));
        QVERIFY(client.compositionPacket() && client.compositionPacket()->preview);
        QTRY_COMPARE(center(),QColor(Qt::cyan));
        client.clearLayerBlendPreview();
        QTRY_COMPARE(center(),QColor(Qt::white));
        words[0]=16;
        QVERIFY(client.configureBlending(id,0,1,0,words,true));
        QVERIFY(client.compositionPacket() && client.compositionPacket()->preview);
        QTRY_COMPARE(center(),QColor(Qt::black));
        client.clearLayerBlendPreview();
        QTRY_COMPARE(center(),QColor(Qt::white));
        QVERIFY(client.configureBlending(id,0,1,0,words,false));
        QTRY_VERIFY(!client.layerEditBusy() && client.compositionPacket() && client.compositionPacket()->info.key.revision==client.revision());
        QTRY_COMPARE(center(),QColor(Qt::black));
    }
    void blendingWindowTransaction(){
        QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.newDocument(256,256);
        QTRY_VERIFY(client.documentWidth()==256 && !client.layerEditBusy());
        QQmlEngine engine;
        engine.rootContext()->setContextProperty("PaintClient",&client);
        QQmlComponent component(&engine,QUrl("qrc:/qml/layers/BlendingWindow.qml"));
        QScopedPointer<QObject> popup(component.create());
        QVERIFY2(popup,qPrintable(component.errorString()));
        const auto depth=client.undoDepth();
        QVariant layer=client.layers().first(),modes=QStringList{"Normal","Dissolve"};
        QVERIFY(QMetaObject::invokeMethod(popup.data(),"openFor",Q_ARG(QVariant,layer),Q_ARG(QVariant,modes)));
        QTest::qWait(80);
        QVERIFY(popup->setProperty("fillValue",.75));
        QVERIFY(popup->setProperty("opacityValue",.5));
        QVERIFY(QMetaObject::invokeMethod(popup.data(),"changed"));
        QTest::qWait(80);
        QCOMPARE(client.undoDepth(),depth);
        QVERIFY(QMetaObject::invokeMethod(popup.data(),"apply"));
        QTRY_COMPARE(client.undoDepth(),depth+1);
        QTRY_COMPARE(client.layers().first().toMap()["fill"].toDouble(),.75);
        QCOMPARE(client.layers().first().toMap()["opacity"].toDouble(),.5);
        client.undo();
        QTRY_COMPARE(client.undoDepth(),depth);
        QTRY_COMPARE(client.layers().first().toMap()["fill"].toDouble(),1.);
    }
    void editableTextAndCurves(){
        QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.newDocument(4096,2160);
        QTRY_VERIFY(client.documentWidth()==4096 && !client.layerEditBusy());
        const auto raster=client.activeLayer();
        QQmlEngine engine;
        QQmlComponent component(&engine);
        component.setData(R"(import QtQuick
            TextEdit {text:"DrawVerse";font.pixelSize:48})",QUrl());
        QScopedPointer<QObject> input(component.create());
        QVERIFY2(input,qPrintable(component.errorString()));
        auto *doc=input->property("textDocument").value<QQuickTextDocument*>();
        QVERIFY(doc);
        QVERIFY(client.commitText(doc,1900,1000,false,0,0,0,0,0,0));
        QTRY_VERIFY(!client.layerEditBusy() && client.activeLayer()!=raster);
        client.selectLayer(raster);
        QTRY_VERIFY(client.activeLayer()==raster && !client.layerEditBusy());
        QQuickWindow window;
        window.resize(640,480);
        auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({640,480});canvas->setClient(&client);window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        if(window.rendererInterface()->graphicsApi()!=QSGRendererInterface::Direct3D11)QSKIP("D3D11 required");
        QTRY_VERIFY2_WITH_TIMEOUT(client.compositionPacket() && canvas->compositionStatistics()["adoptions"].toULongLong()>0,qPrintable(client.compositionFallback()),15000);
        QVERIFY(client.beginAdjustment(0));
        QTRY_VERIFY(!client.adjustmentBusy());
        QVERIFY(client.adjustmentGpuPreview());
        const auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();
        for(int step=0;step<6;++step){
            QVariantList curve{QVariantList{0.,0.},QVariantList{1.,.95-step*.08}},curves,modes;
            for(int i=0;i<4;++i){curves.append(QVariant(curve));modes.append(QVariant(QVariantList{}));}
            QVERIFY(client.updateAdjustmentControls(0,{{"neutral",false},{"curves",curves},{"modes",modes}}));
            QTRY_VERIFY(!client.adjustmentBusy());
            QTest::qWait(30);
            QVERIFY(client.adjustmentGpuPreview());
        }
        QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),uploads);
        QVERIFY(client.finishAdjustment(false));QTRY_VERIFY(!client.adjustmentActive());
    }
    void viewport4096NavigationAndCurves(){
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());client.newDocument(4096,2160);
        QTRY_VERIFY(client.documentWidth()==4096 && !client.layerEditBusy());
        QQuickWindow window;window.resize(640,480);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({640,480});canvas->setClient(&client);window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("D3D11 required");
        QTRY_VERIFY_WITH_TIMEOUT(client.compositionPacket() && canvas->compositionStatistics()["adoptions"].toULongLong()>0,30000);
        QTRY_COMPARE(client.compositionPacket()->pixels,requestedPixels(*canvas,window));
        const auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();
        for(int i=0;i<8;++i){QWheelEvent wheel(QPointF(320,240),window.mapToGlobal(QPoint(320,240)),{},QPoint(0,i%2?-120:120),Qt::NoButton,Qt::NoModifier,Qt::NoScrollPhase,false);QCoreApplication::sendEvent(&window,&wheel);QTest::qWait(35);}
        QTRY_COMPARE(client.compositionPacket()->pixels,requestedPixels(*canvas,window));QCOMPARE(client.compositionPacket()->region,canvas->prefetchedDocumentRect());
        QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),uploads);
        QVERIFY2(client.lastError().isEmpty(),qPrintable(client.lastError()));
        QVERIFY(client.beginAdjustment(0));QTRY_VERIFY(!client.adjustmentBusy());QVERIFY(client.adjustmentGpuPreview());
        QVariantList curve{QVariantList{0.,0.},QVariantList{1.,.8}},curves,modes;
        for(int i=0;i<4;++i){curves.append(QVariant(curve));modes.append(QVariant(QVariantList{}));}
        QVERIFY(client.updateAdjustmentControls(0,{{"neutral",false},{"curves",curves},{"modes",modes}}));
        canvas->zoomBy(1.2);QTest::qWait(60);QVERIFY(client.adjustmentGpuPreview());QTRY_COMPARE(client.compositionPacket()->pixels,requestedPixels(*canvas,window));
        QVERIFY(client.finishAdjustment(false));QTRY_VERIFY(!client.adjustmentActive());
    }
    void configuredGpuBudgetFallsBackToCpu_data(){
        QTest::addColumn<int>("side");QTest::newRow("small-fits")<<128;QTest::newRow("large-exceeds")<<2048;QTest::newRow("tight-pages")<<2049;QTest::newRow("below-minimum")<<2050;
    }
    void configuredGpuBudgetFallsBackToCpu(){
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");
        QFETCH(int,side);
        const auto oldMemory=CompositionBudget::memoryBytes.load(),oldCache=CompositionBudget::cacheBytes.load(),oldGpu=CompositionBudget::gpuBytes.load();
        auto restore=qScopeGuard([&]{CompositionBudget::memoryBytes=oldMemory;CompositionBudget::cacheBytes=oldCache;CompositionBudget::gpuBytes=oldGpu;});
        QTemporaryDir temp;const auto path=temp.filePath("prefs.ini");
        {QSettings settings(path,QSettings::IniFormat);settings.setValue("performance/gpuMiB",side==2049?16:side==2050?1:64);settings.sync();}
        PaintCoreClient client(nullptr,path);QTRY_VERIFY(client.ready());client.newDocument(side,side);
        QTRY_VERIFY(client.documentWidth()==side && !client.layerEditBusy());
        QQuickWindow window;window.resize(256,256);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({256,256});canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("D3D11 required");
        if(side!=2050){
            QTRY_VERIFY(canvas->compositionStatistics()["nodeRequest"].toULongLong()>0);
            QTRY_COMPARE(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision());
            const auto bytes=canvas->compositionStatistics()["textureBytes"].toULongLong();
            QVERIFY(bytes>0 && bytes<=CompositionBudget::gpuBytes.load());
            qInfo()<<"GPU composition bytes"<<bytes<<"budget"<<CompositionBudget::gpuBytes.load();
            QCOMPARE(canvas->compositionStatistics()["failures"].toInt(),0);
        }else{
            QTRY_VERIFY(canvas->compositionStatistics()["fallback"].toString().contains("budget"));
            QTRY_VERIFY(!client.frame().isNull() && client.frameRevision()==client.revision());
        }
        QVERIFY(!window.grabWindow().isNull());
    }
    void panReprojectsPreviouslyOutsidePixels(){
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());client.newDocument(1024,256);
        QTRY_VERIFY(client.documentWidth()==1024 && !client.layerEditBusy());
        client.setBrushColor(Qt::red);client.setBrushRadius(24);client.brushLibrary()->setPressureSize(false);client.brushLibrary()->setPressureFlow(false);
        const auto depth=client.undoDepth();InputSample input;input.position={800,128};QVERIFY(client.beginStroke(input));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
        QQuickWindow window;window.resize(256,192);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({256,192});canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();canvas->forceActiveFocus();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("D3D11 required");
        QTRY_VERIFY(client.compositionPacket());QTRY_VERIFY(canvas->compositionStatistics()["adoptions"].toULongLong()>0);
        QVERIFY(client.compositionPacket()->region.contains(QPointF(800,128)));
        QCOMPARE(client.compositionPacket()->pixels,QSize(1024,256));
        QTest::mousePress(&window,Qt::MiddleButton,Qt::NoModifier,{230,96});
        QTest::mouseMove(&window,{30,96});
        QTRY_VERIFY(client.compositionPacket()->region.contains(QPointF(800,128)));
        const QPointF origin=canvas->documentPoint({0,0});
        const QPointF local=QPointF(800,128)-origin;
        const auto shot=window.grabWindow();const qreal dpr=window.devicePixelRatio();
        const auto pixel=shot.pixelColor(qRound(local.x()*dpr),qRound(local.y()*dpr));
        QVERIFY2(pixel.red()>240 && pixel.green()<20 && pixel.blue()<20,qPrintable(pixel.name()));
        QTest::mouseRelease(&window,Qt::MiddleButton,Qt::NoModifier,{30,96});
        QCOMPARE(client.undoDepth(),depth+1);
    }
    void paintedPixelsRemainVisibleDuringNavigation(){
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");
        qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","0");
        const auto restore=qScopeGuard([]{qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");});
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());client.newDocument(256,192);
        QTRY_VERIFY(client.ready() && client.documentWidth()==256 && !client.layerEditBusy());
        client.setBrushColor(Qt::red);client.setBrushRadius(35);client.brushLibrary()->setPressureSize(false);client.brushLibrary()->setPressureFlow(false);
        InputSample input;input.position={128,96};const auto depth=client.undoDepth();
        QVERIFY(client.beginStroke(input));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
        QQuickWindow window;window.resize(512,384);auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({512,384});canvas->setClient(&client);window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("D3D11 required");
        QTRY_COMPARE(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision());
        QTRY_VERIFY(canvas->compositionStatistics()["adoptions"].toULongLong()>0);
        for(int i=0;i<6;++i){
            canvas->zoomBy(i%2?1/1.15:1.15);
            if(i%3==0){const auto before=client.undoDepth();input.position={30.,30.+i};QVERIFY(client.beginStroke(input));client.endStroke();QTRY_COMPARE(client.undoDepth(),before+1);}
            for(int frame=0;frame<3;++frame){
                const auto shot=window.grabWindow();QVERIFY(!shot.isNull());
                const auto color=shot.pixelColor(shot.width()/2,shot.height()/2);
                QVERIFY2(color.red()>240 && color.green()<20 && color.blue()<20,qPrintable(QString("frame %1/%2 center %3").arg(i).arg(frame).arg(color.name())));
                QTest::qWait(16);
            }
        }
        QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void zoomKeepsCompositionPresentation(){
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready());client.newDocument(256,192);
        QTRY_VERIFY(client.ready() && client.documentWidth()==256);
        QQuickWindow window;window.resize(512,384);
        auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({512,384});canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("D3D11 required");
        QTRY_COMPARE(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision());
        QTRY_VERIFY(canvas->compositionStatistics()["adoptions"].toULongLong()>0);
        QTRY_VERIFY(canvas->compositionStatistics()["nodeRequest"].toULongLong()>0);
        auto observed=std::make_shared<CanvasPresentationObservation>(512);canvas->observePresentation(observed);
        for(int i=0;i<6;++i){
            canvas->zoomBy(i%2?1/1.1:1.1);
            QTest::qWait(60);
            QTRY_VERIFY(client.compositionPacket() && client.compositionPacket()->pixels==requestedPixels(*canvas,window));
            window.update();QTest::qWait(30);
        }
        const auto samples=observed->samples();QVERIFY(samples.size()>2);
        for(const auto &sample:samples)QVERIFY2(sample.identity.valid && sample.identity.composition,"zoom exposed a CPU/empty presentation");
        QCOMPARE(observed->overflow(),quint64(0));
        QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void denseImageSmallStrokeReadsOnlyChangedTiles(){
        const auto path=qEnvironmentVariable("DRAWVERSE_DENSE_PAINT_IMAGE");
        if(path.isEmpty())QSKIP("Set DRAWVERSE_DENSE_PAINT_IMAGE to a dense 4096x2160 PNG");
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","0");
        const auto restore=qScopeGuard([]{qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");});
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());QVERIFY(client.openDocument(QUrl::fromLocalFile(path)));
        QTRY_VERIFY_WITH_TIMEOUT(!client.fileBusy() && client.documentWidth()==4096 && client.documentHeight()==2160,30000);
        QQuickWindow window;window.resize(640,480);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({640,480});canvas->setClient(&client);window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("D3D11 required");
        QTRY_VERIFY_WITH_TIMEOUT(client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision(),30000);
        QVERIFY(client.compositionPacket()->tiles.size()>2048);
        // Revision zero is also the initial counter value. Exclude the first
        // full-image upload from the following incremental-stroke measurement.
        QTRY_VERIFY_WITH_TIMEOUT(canvas->compositionStatistics()["uploads"].toULongLong()>0,30000);
        client.setBrushRadius(3);
        QJsonArray rows;
        for(int i=0;i<3;++i){
            QHash<quint64,const CompositionTileData*> previous;
            const auto beforePacket=client.compositionPacket();
            for(int at=0;at<beforePacket->tiles.size();++at)previous.insert(beforePacket->tiles[at].content_id,beforePacket->data[at].get());
            const auto undo=client.undoDepth();const auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();
            client.setBrushColor(i<2?Qt::red:Qt::blue);InputSample input;input.position={24.5+i*128.,32.5};
            QElapsedTimer elapsed;elapsed.start();QVERIFY(client.beginStroke(input));client.endStroke();
            QTRY_COMPARE(client.undoDepth(),undo+1);
            QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision(),30000);
            const auto reads=client.compositionPacket()->transportReadTiles;
            qInfo()<<"dense stroke"<<i<<"read tiles"<<reads<<"commit/display ms"<<elapsed.elapsed();
            rows.append(QJsonObject{{"index",i},{"read_tiles",double(reads)},{"commit_display_ms",double(elapsed.elapsed())}});
            save("dense-small-strokes",{{"rows",rows}});
            const auto afterPacket=client.compositionPacket();
            for(int at=0;at<afterPacket->tiles.size();++at)if(previous.contains(afterPacket->tiles[at].content_id))
                QCOMPARE(afterPacket->data[at].get(),previous.value(afterPacket->tiles[at].content_id));
            QVERIFY2(reads<=4,"Small stroke reread unchanged dense image tiles");
            QVERIFY(canvas->compositionStatistics()["uploads"].toULongLong()-uploads<=4);
        }
        const auto undo=client.undoDepth();InputSample input;input.position={100,256};
        QElapsedTimer clock;clock.start();quint64 seen=client.compositionPacket()->info.key.revision;int updates=0;qint64 last=0,maxGap=0;
        QVERIFY(client.beginStroke(input));
        for(int i=0;i<96;++i){input.position={100.+i*4.,256.};input.timestamp+=8000000;client.strokeTo(input);QTest::qWait(8);
            const auto revision=canvas->compositionStatistics()["nodeRevision"].toULongLong();
            if(revision!=seen){const auto now=clock.elapsed();maxGap=std::max(maxGap,now-last);last=now;seen=revision;++updates;}
        }
        client.endStroke();QTRY_COMPARE(client.undoDepth(),undo+1);
        QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision(),30000);
        qInfo()<<"dense sustained updates"<<updates<<"input/display ms"<<clock.elapsed()<<"max sampled gap ms"<<maxGap;
        QVERIFY(updates>1);
        save("dense-sustained",{{"updates",updates},{"elapsed_ms",double(clock.elapsed())},{"max_gap_ms",double(maxGap)}});
        QVERIFY2(client.lastError().isEmpty(),qPrintable(client.lastError()));
    }
    void largeRoundBrush_data(){
        QTest::addColumn<int>("width");QTest::addColumn<int>("height");
        QTest::newRow("8888")<<8888<<6666;
        QTest::newRow("soloStress")<<8888<<6666;
        QTest::newRow("stackStress")<<8888<<6666;
        QTest::newRow("stackSelected")<<8888<<6666;
        QTest::newRow("stackSmall")<<8888<<6666;
        QTest::newRow("stackSmallSelected")<<8888<<6666;
        QTest::newRow("selectedPaint")<<8888<<6666;
        QTest::newRow("selectedErase")<<8888<<6666;
        QTest::newRow("eraseStress")<<8888<<6666;
        QTest::newRow("smudgeStress")<<8888<<6666;
        QTest::newRow("combined")<<8888<<6666;
        QTest::newRow("selected")<<8888<<6666;
        QTest::newRow("empty")<<8888<<6666;
        QTest::newRow("nested")<<8888<<6666;
        QTest::newRow("16000")<<16000<<12000;
    }
    void largeRoundBrush(){
        QFETCH(int,width);QFETCH(int,height);
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","0");
        const auto restore=qScopeGuard([]{qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");});
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.initializeCanvasMetadata("large",300,32);client.newDocument(width,height);
        QTRY_VERIFY(client.documentWidth()==width && !client.layerEditBusy());
        QCOMPARE(client.documentDpi(),300);
        const bool selected=QByteArray(QTest::currentDataTag())=="selected";
        const auto tag=QByteArray(QTest::currentDataTag());
        const bool selectedStress=tag=="selectedPaint" || tag=="selectedErase";
        const bool eraseStress=tag=="eraseStress" || tag=="selectedErase";
        const bool smudgeStress=QByteArray(QTest::currentDataTag())=="smudgeStress";
        const bool stack=tag.startsWith("stack");
        const bool isolated=stack || tag=="soloStress";
        const bool combined=isolated || selectedStress || eraseStress || smudgeStress || QByteArray(QTest::currentDataTag())=="combined";
        const bool nested=(!isolated && combined) || selected || QByteArray(QTest::currentDataTag())=="nested";
        if(stack){
            client.setBrushRadius(1000);
            for(int i=0;i<6;++i){
                const auto id=client.activeLayer();
                client.addLayer("painted");QTRY_VERIFY(client.activeLayer()!=id && !client.layerEditBusy());
                InputSample s;s.pressure=1;s.position={width/2.+(i-3)*500.,height/2.};
                client.setBrushColor(QColor::fromHsv(40*i,200,180));
                const auto depth=client.undoDepth();
                QVERIFY(client.beginStroke(s));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
            }
            const auto id=client.activeLayer();
            client.addLayer("target");QTRY_VERIFY(client.activeLayer()!=id && !client.layerEditBusy());
        }
        if(QByteArray(QTest::currentDataTag())=="empty"){
            for(int i=0;i<32;++i){
                client.addLayer("empty");QTRY_COMPARE(client.layers().size(),i+2);
            }
        }
        if(nested){
            auto add=[&](QString name){
                const auto depth=client.undoDepth();client.addLayer(name);QTRY_COMPARE(client.undoDepth(),depth+1);
            };
            add("target");const auto target=client.activeLayer();
            add("upper");const auto upper=client.activeLayer();
            client.setBrushRadius(1000);client.setBrushColor(Qt::yellow);
            const auto depth=client.undoDepth();
            InputSample dab;dab.position={width/2.+1500,height/2.+1500};dab.pressure=1;
            QVERIFY(client.beginStroke(dab));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
            QVERIFY(client.addMask(upper));QTRY_VERIFY(!client.layerEditBusy() && client.activeLayer()!=upper);
            client.selectLayer(upper);QTRY_VERIFY(client.activeLayer()==upper && !client.layerEditBusy());
            for(int i=0;i<8;++i){
                const auto old=client.activeLayer();
                QVERIFY(client.groupLayer(old,"nested"));QTRY_VERIFY(!client.layerEditBusy() && client.activeLayer()!=old);
            }
            if(combined){
                for(int i=0;i<32;++i)add("empty");
                for(int i=0;i<2;++i){
                    add(i?"clip":"base");
                    client.setBrushRadius(300);
                    client.setBrushColor(i?Qt::blue:Qt::yellow);
                    const auto before=client.undoDepth();
                    dab.position={width/2.+i*100.,height/2.+850};
                    QVERIFY(client.beginStroke(dab));client.endStroke();QTRY_COMPARE(client.undoDepth(),before+1);
                }
                QVERIFY(client.setLayerClipping(client.activeLayer(),true));QTRY_VERIFY(!client.layerEditBusy());
            }else for(int i=0;i<6;++i){
                add("empty");
                if(i>=4){QVERIFY(client.setLayerClipping(client.activeLayer(),true));QTRY_VERIFY(!client.layerEditBusy());}
            }
            client.selectLayer(target);QTRY_VERIFY(client.activeLayer()==target && !client.layerEditBusy());
        }
        QQuickWindow window;window.resize(1000,600);auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({1000,600});canvas->setClient(&client);window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));
        if(window.rendererInterface()->graphicsApi()!=QSGRendererInterface::Direct3D11)QSKIP("D3D11 required");
        canvas->actualSize();canvas->zoomBy((nested?.09:.1)/window.devicePixelRatio());
        client.setBrushRadius(1000);client.setBrushSpacing(.14);client.setBrushOpacity(1);client.setBrushColor(Qt::red);
        QTRY_COMPARE(qRound(client.brushSpacing()*50),7);
        QCOMPARE(client.brushRadius()*2,2000.);QCOMPARE(client.brushOpacity(),1.);
        const auto ready=[&]{return client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision() && canvas->compositionStatistics()["nodeRequest"].toULongLong()>0;};
        QTRY_VERIFY_WITH_TIMEOUT(ready(),15000);QTest::qWait(250);
        if(eraseStress || smudgeStress){
            for(int side=0;side<(smudgeStress?2:1);++side){
                client.setBrushColor(side?Qt::blue:Qt::red);
                const auto depth=client.undoDepth();
                InputSample paint;paint.position={width/2.+(side?980:-2240),height/2.};paint.pressure=1;
                QVERIFY(client.beginStroke(paint));
                for(int j=0;j<(side?9:32);++j){paint.position.rx()+=140;paint.timestamp+=10000000;client.strokeTo(paint);}
                client.endStroke();QTRY_COMPARE_WITH_TIMEOUT(client.undoDepth(),depth+1,15000);
            }
            if(eraseStress)client.activateEraser();else{client.activateSmudge();client.setSmudgeStrength(.5);}
            client.setBrushRadius(1000);client.setBrushSpacing(.14);client.setBrushOpacity(1);
            QTRY_VERIFY(ready());QTest::qWait(250);
        }
        if(selected || selectedStress || tag.endsWith("Selected")){
            client.setSelectionFeather(4);
            QVERIFY(client.editSelectionPath({{2100,2550},{6500,2400},{6800,4500},{2200,4250}},0,false));
            QTRY_VERIFY(client.selectionEnabled() && !client.layerEditBusy());
            QTRY_VERIFY_WITH_TIMEOUT(ready(),15000);QTest::qWait(250);
        }
        const auto undo=client.undoDepth();
        auto *recorder=static_cast<Replay*>(client.replay());
        const auto capture=qgetenv("DV_BENCH_REPLAY");
        if(!capture.isEmpty()) {
            recorder->setGpuMode(capture=="gpu");
            recorder->setRecording(true);
            QTRY_VERIFY(recorder->count()>0);
        }
        InputSample input;input.position={width/2.-1120,height/2.};input.pressure=1.;
        QElapsedTimer clock;clock.start();quint64 seen=client.revision();int updates=0;qint64 last=0,maxGap=0;
        if(combined){
            QCOMPARE(client.brushRadius(),1000.);
            if(tag.startsWith("stackSmall")) client.setBrushRadius(20);
            QVERIFY(qAbs(client.brushSpacing()-.14)<1e-5);
            QCOMPARE(client.brushOpacity(),1.);
            if(smudgeStress){
                const auto initial=window.grabWindow();
                QVERIFY(initial.pixelColor(initial.width()/2,initial.height()/2).blue()>240);
            }
            clock.restart();
            input.position.setX(width/2.-2240);
            const auto start=InteractionTrace::now();
            qint64 previous=start,peak=0,first=0,lastInput=start,maxInputGap=0;
            QList<qint64> gaps;
            QVERIFY(client.beginStroke(input));
            auto sample=[&]{
                const auto stats=canvas->compositionStatistics();

                const auto revision=stats["revision"].toULongLong();
                const auto stamp=stats["lastSubmitNs"].toLongLong();
                if(revision>seen && stamp>previous){
                    if(!first)first=stamp-start;
                    else {gaps.append(stamp-previous);peak=std::max(peak,stamp-previous);}
                    previous=stamp;seen=revision;
                }
            };
            // qWait(1) can sleep an entire Windows timer tick, delivering
            // input in 16 ms bursts and missing intermediate frame signals.
            QEventLoop inputLoop;
            QTimer tick;
            tick.setTimerType(Qt::PreciseTimer);
            connect(&tick,&QTimer::timeout,&inputLoop,&QEventLoop::quit);
            tick.start(1);
            for(int i=1;i<=128;++i){
                while(InteractionTrace::now()-start<i*2500000LL){inputLoop.exec();sample();}
                const auto now=InteractionTrace::now();
                maxInputGap=std::max(maxInputGap,now-lastInput);lastInput=now;
                input.position.rx()+=35.;input.timestamp+=2500000;client.strokeTo(input);
            }
            tick.stop();
            client.endStroke();
            while(clock.elapsed()<10000 && (client.undoDepth()!=undo+1 || !ready())){
                QTest::qWait(1);sample();
            }
            if(!capture.isEmpty()) {
                qInfo()<<"replay frames"<<recorder->count()<<"ms"<<clock.elapsed();
                recorder->setRecording(false);
                QVERIFY(recorder->count()>1);
            }
            qInfo()<<"combined error"<<client.lastError()<<client.drawing()<<client.undoDepth();
            qInfo()<<"combined ms first/max/total"<<first/1e6<<peak/1e6<<clock.elapsed()<<"updates"<<gaps.size()+1<<"max input gap ms"<<maxInputGap/1e6;
            QCOMPARE(client.undoDepth(),undo+1);QVERIFY(ready());
            QVERIFY(client.lastError().isEmpty());
            QVERIFY(gaps.size()>1);
            const auto image=window.grabWindow();QVERIFY(!image.isNull());
            const auto center=image.pixelColor(image.width()/2,image.height()/2);
            qInfo()<<"combined center"<<center;
            QVERIFY(client.cpuDisplaySuppressed());
            QElapsedTimer pick;pick.start();
            QColor picked;
            while(!picked.isValid() && pick.elapsed()<2000){
                picked=client.samplePickingPixel(width/2.,height/2.);
                if(!picked.isValid())QTest::qWait(1);
            }
            QVERIFY(picked.isValid());
            qInfo()<<"pick ms"<<pick.elapsed();
            QVERIFY(qAbs(picked.green()-center.green())<4);
            QCOMPARE(client.samplePickingPixel(width/2.+1,height/2.),picked);
            QVERIFY(client.cpuDisplaySuppressed());
            client.releasePickingView();
            if(eraseStress)QVERIFY(center.green()>240);
            else QVERIFY(center.green()<128);
            if(smudgeStress){
                QVERIFY(center.red()>128);
                bool mixed=false;
                for(int x=image.width()/2;x<image.width();++x){
                    const auto c=image.pixelColor(x,image.height()/2);
                    if(c.red()>32 && c.blue()>32 && c.green()<50){mixed=true;break;}
                }
                QVERIFY(mixed);
            }
            return;
        }
        QVERIFY(client.beginStroke(input));
        for(int i=1;i<=64;++i){
            input.position.rx()+=35.;input.timestamp+=8000000;client.strokeTo(input);QTest::qWait(8);
            const auto revision=canvas->compositionStatistics()["nodeRevision"].toULongLong();
            if(revision!=seen){const auto now=clock.elapsed();maxGap=std::max(maxGap,now-last);last=now;seen=revision;++updates;}
        }
        const auto drag=clock.elapsed();client.endStroke();
        QTRY_COMPARE_WITH_TIMEOUT(client.undoDepth(),undo+1,15000);
        QTRY_VERIFY2_WITH_TIMEOUT(ready(),qPrintable(canvas->compositionStatistics()["fallback"].toString()),15000);
        qInfo()<<"large brush"<<width<<"updates"<<updates<<"drag ms"<<drag<<"max sampled gap"<<maxGap
               <<"settled ms"<<clock.elapsed()<<"uploads"<<canvas->compositionStatistics()["uploads"];
        QVERIFY(updates>1);QVERIFY2(client.lastError().isEmpty(),qPrintable(client.lastError()));
        auto shot=window.grabWindow();QVERIFY(!shot.isNull());
        QVERIFY(shot.pixelColor(shot.width()/2,shot.height()/2).green()<128);
        if(!nested || selected)return;
        qInfo()<<"ops"<<client.compositionPacket()->operations.size()<<"surfaces"<<client.compositionPacket()->surfaceCount;
        const auto curveUploads=canvas->compositionStatistics()["uploads"].toULongLong();
        QVERIFY(client.beginAdjustment(0));QTRY_VERIFY(!client.adjustmentBusy());QVERIFY(client.adjustmentGpuPreview());
        QVariantList curve{QVariantList{0.,0.},QVariantList{1.,.8}},curves,modes;
        for(int i=0;i<4;++i){curves.append(QVariant(curve));modes.append(QVariant(QVariantList{}));}
        QVERIFY(client.updateAdjustmentControls(0,{{"neutral",false},{"curves",curves},{"modes",modes}}));QTRY_VERIFY(!client.adjustmentBusy());QVERIFY(client.adjustmentGpuPreview());
        QTest::qWait(150);shot=window.grabWindow();QVERIFY(shot.pixelColor(shot.width()/2,shot.height()/2).red()<240);
        qInfo()<<"paged curve source uploads"<<(canvas->compositionStatistics()["uploads"].toULongLong()-curveUploads);
        const auto localized=[&]{
            const auto area=canvas->compositionStatistics()["lastDirtyArea"].toULongLong();
            return area>0 && area<quint64(width)*height/2;
        };
        qInfo()<<"curve area"<<canvas->compositionStatistics()["lastDirtyArea"];
        QVERIFY(localized());
        QVERIFY(client.finishAdjustment(false));QTRY_VERIFY(!client.adjustmentActive());QTRY_VERIFY_WITH_TIMEOUT(ready(),30000);
        QVERIFY(client.beginTransform());QTRY_VERIFY_WITH_TIMEOUT(client.transformActive() && !client.transformBusy(),15000);
        auto points=client.transformPoints();QCOMPARE(points.size(),16);
        for(bool warp:{false,true}){
            QElapsedTimer elapsed;elapsed.start();
            QList<qint64> timings;
            for(int step=0;step<24;++step){
                const auto start=elapsed.nsecsElapsed();
                const int delta=step<12?10:-10;
                if(warp)points[5]=points[5].toPointF()+QPointF(delta,delta);
                else for(auto &v:points)v=v.toPointF()+QPointF(delta,0);
                QVERIFY(client.updateTransform(points,warp,2));
                const auto adopted=[&]{
                    const auto packet=client.compositionPacket();
                    return packet && packet->transform &&
                        canvas->compositionStatistics()["lastSubmitGeometry"].toULongLong()==packet->geometrySequence;
                };
                while(!adopted() && elapsed.nsecsElapsed()-start<10000000000LL)QTest::qWait(1);
                QVERIFY(adopted());
                timings.append((elapsed.nsecsElapsed()-start)/1000);
            }
            std::sort(timings.begin(),timings.end());
            qInfo()<<"drag frames"<<warp<<"us median/p95/max"<<timings[12]<<timings[22]<<timings.last();
            QVERIFY(localized());
        }
        canvas->forceActiveFocus();
        QTest::keyClick(&window,Qt::Key_Escape);
        QTRY_VERIFY(!client.transformActive() && !client.transformBusy());
        QCOMPARE(client.undoDepth(),undo+1);
    }
    void pagedLargeCanvas_data(){
        QTest::addColumn<int>("side");QTest::addColumn<bool>("dense");QTest::addColumn<int>("gpuMiB");
        QTest::newRow("wide-8888")<<8888<<false<<0;
        QTest::newRow("over-device-17000")<<17000<<false<<0;
        QTest::newRow("dense-8888")<<8888<<true<<0;
        QTest::newRow("dense-paged-budget-8888")<<8888<<true<<128;
    }
    void pagedLargeCanvas(){
        QFETCH(int,side);QFETCH(bool,dense);QFETCH(int,gpuMiB);
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","0");
        const auto restore=qScopeGuard([]{qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");});
        QTemporaryDir temp;const auto prefs=temp.filePath("prefs.ini");
        {QSettings settings(prefs,QSettings::IniFormat);settings.setValue("performance/gpuMiB",gpuMiB);settings.sync();}
        PaintCoreClient client(nullptr,prefs);QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.newDocument(side,5000);QTRY_VERIFY(client.documentWidth()==side && !client.layerEditBusy());
        if(dense){
            QImage image(side,5000,QImage::Format_RGBA8888);
            for(int y=0;y<image.height();++y){auto *row=image.scanLine(y);for(int x=0;x<side;++x){row[x*4]=254;row[x*4+1]=quint8(x/64);row[x*4+2]=quint8(y/64);row[x*4+3]=255;}}
            const auto path=temp.filePath("dense.png");QVERIFY(image.save(path));image={};
            const auto generation=client.generation();QVERIFY(client.openDocument(QUrl::fromLocalFile(path)));
            QTRY_VERIFY_WITH_TIMEOUT(!client.fileBusy() && client.generation()!=generation,60000);
        }
        QQuickWindow window;window.resize(1000,600);auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({1000,600});canvas->setClient(&client);window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("D3D11 required");
        canvas->actualSize();canvas->zoomBy(.1/window.devicePixelRatio());
        const auto ready=[&]{return client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision() && canvas->compositionStatistics()["nodeRequest"].toULongLong()>0;};
        QTRY_VERIFY2_WITH_TIMEOUT(ready(),qPrintable(canvas->compositionStatistics()["fallback"].toString()),30000);
        QTest::qWait(250);
        if(dense)QVERIFY(client.compositionPacket()->tiles.size()>10000);
        auto shot=window.grabWindow();QVERIFY(!shot.isNull());
        const auto center=shot.pixelColor(shot.width()/2,shot.height()/2);QVERIFY2(center.red()>=254 && (dense || (center.green()>=254 && center.blue()>=254)),qPrintable(center.name()));
        QVERIFY(canvas->compositionStatistics()["textureBytes"].toULongLong()<=CompositionBudget::gpuBytes.load());
        if(!dense)QVERIFY(canvas->compositionStatistics()["textureBytes"].toULongLong()<128ull*1024*1024);
        client.setBrushColor(Qt::red);client.setBrushRadius(48);
        const auto depth=client.undoDepth();
        InputSample input;input.position={double(side)/2,2500};QVERIFY(client.beginStroke(input));client.strokeTo({{double(side)/2+100,2500},1});client.endStroke();
        QTRY_COMPARE(client.undoDepth(),depth+1);QTRY_VERIFY_WITH_TIMEOUT(ready(),30000);QTest::qWait(100);
        qInfo()<<"paged drawing"<<side<<"dense"<<dense<<"GPU bytes"<<canvas->compositionStatistics()["textureBytes"]<<"damage"<<canvas->compositionStatistics()["lastDirtyArea"]<<"source reads"<<client.compositionPacket()->transportReadTiles<<"tiles"<<client.compositionPacket()->tiles.size();
        QVERIFY(canvas->compositionStatistics()["lastDirtyArea"].toULongLong()<=2ull*1024*1024);
        shot=window.grabWindow();const auto red=shot.pixelColor(shot.width()/2,shot.height()/2);QVERIFY2(red.red()>240 && red.green()<20,qPrintable(red.name()));
        const auto curveUploads=canvas->compositionStatistics()["uploads"].toULongLong();
        QVERIFY(client.beginAdjustment(0));QTRY_VERIFY(!client.adjustmentBusy());QVERIFY(client.adjustmentGpuPreview());
        QVariantList curve{QVariantList{0.,0.},QVariantList{1.,.8}},curves,modes;
        for(int i=0;i<4;++i){curves.append(QVariant(curve));modes.append(QVariant(QVariantList{}));}
        QVERIFY(client.updateAdjustmentControls(0,{{"neutral",false},{"curves",curves},{"modes",modes}}));QTRY_VERIFY(!client.adjustmentBusy());QVERIFY(client.adjustmentGpuPreview());
        QTest::qWait(150);shot=window.grabWindow();QVERIFY(shot.pixelColor(shot.width()/2,shot.height()/2).red()<240);
        qInfo()<<"paged curve source uploads"<<(canvas->compositionStatistics()["uploads"].toULongLong()-curveUploads);
        QVERIFY(client.finishAdjustment(false));QTRY_VERIFY(!client.adjustmentActive());QTRY_VERIFY_WITH_TIMEOUT(ready(),30000);
        client.undo();QTRY_COMPARE(client.undoDepth(),depth);QTRY_VERIFY_WITH_TIMEOUT(ready(),30000);QTest::qWait(100);
        shot=window.grabWindow();const auto restored=shot.pixelColor(shot.width()/2,shot.height()/2);
        if(dense)QCOMPARE(restored,center);else QVERIFY(restored.green()>250);
    }
    void paintingImageBudgetRemainsOnGpu_data(){
        QTest::addColumn<int>("extraLayers");QTest::newRow("three-layers")<<2;QTest::newRow("five-layers")<<4;
    }
    void paintingImageBudgetRemainsOnGpu(){
        QFETCH(int,extraLayers);
        const auto path=qEnvironmentVariable("DRAWVERSE_BUDGET_PAINT_IMAGE");
        if(path.isEmpty())QSKIP("Set DRAWVERSE_BUDGET_PAINT_IMAGE to the user PNG");
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","0");
        auto restore=qScopeGuard([]{qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");});
        QTemporaryDir temp;const auto prefs=temp.filePath("prefs.ini");
        {QSettings settings(prefs,QSettings::IniFormat);settings.setValue("storage/memoryMiB",64);settings.sync();}
        PaintCoreClient client(nullptr,prefs);QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        QVERIFY(client.openDocument(QUrl::fromLocalFile(path)));
        QTRY_VERIFY_WITH_TIMEOUT(!client.fileBusy() && client.documentWidth()==4096 && client.documentHeight()==1782,30000);
        QQuickWindow window;window.resize(640,480);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({640,480});canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("D3D11 required");
        const auto ready=[&]{return client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision();};
        QTRY_VERIFY2_WITH_TIMEOUT(ready(),qPrintable(canvas->compositionStatistics()["fallback"].toString()),30000);
        // Three independent dense rasters exceed the old 4096 tiles / 256 MiB.
        for(int i=0;i<extraLayers;++i){
            const auto depth=client.undoDepth();client.addLayer(QString("budget-%1").arg(i));QTRY_COMPARE(client.undoDepth(),depth+1);
            client.setBrushColor(QColor::fromHsv(i*70,255,220));client.activateBucket();QVERIFY(client.bucketFill({0,0}));QTRY_COMPARE_WITH_TIMEOUT(client.undoDepth(),depth+2,30000);QTRY_VERIFY(!client.layerEditBusy());
            QTRY_VERIFY2_WITH_TIMEOUT(ready(),qPrintable(canvas->compositionStatistics()["fallback"].toString()),30000);
        }
        QVERIFY(client.compositionPacket()->tiles.size()>(extraLayers==4?8192:4096));
        QVERIFY(canvas->compositionStatistics()["textureBytes"].toULongLong()>256ull*1024*1024);
        const auto shot=window.grabWindow();QVERIFY(!shot.isNull());
        const auto actual=shot.pixelColor(shot.width()/2,shot.height()/2),expected=QColor::fromHsv((extraLayers-1)*70,255,220);
        QVERIFY2(std::abs(actual.red()-expected.red())<=1 && std::abs(actual.green()-expected.green())<=1 && std::abs(actual.blue()-expected.blue())<=1,qPrintable(actual.name()));
        client.activateBrush();client.setBrushColor(Qt::green);client.setBrushRadius(3);
        for(int i=0;i<3;++i){
            const auto depth=client.undoDepth();InputSample input;input.position={24.+i*128.,32.};
            QVERIFY(client.beginStroke(input));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
            QTRY_VERIFY2_WITH_TIMEOUT(ready(),qPrintable(canvas->compositionStatistics()["fallback"].toString()),30000);
            qInfo()<<"image budget stroke"<<i<<"read tiles"<<client.compositionPacket()->transportReadTiles;
            QVERIFY(client.compositionPacket()->transportReadTiles<=4);
            canvas->zoomBy(i%2?1/1.2:1.2);QTest::qWait(60);
        }
        QVERIFY(client.beginAdjustment(0));QTRY_VERIFY(!client.adjustmentBusy());QVERIFY(client.adjustmentGpuPreview());
        QVERIFY(client.finishAdjustment(false));QTRY_VERIFY(!client.adjustmentActive());QTRY_VERIFY_WITH_TIMEOUT(ready(),30000);
        qInfo()<<"image budget tiles"<<client.compositionPacket()->tiles.size()<<"GPU bytes"<<canvas->compositionStatistics()["textureBytes"];
        QCOMPARE(canvas->compositionStatistics()["failures"].toInt(),0);
        QVERIFY2(client.lastError().isEmpty(),qPrintable(client.lastError()));
    }
    void workerNotificationLatency(){
        QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.newDocument(256,256);
        QTRY_VERIFY(client.documentWidth()==256 && !client.layerEditBusy());
        // Wait on the UI signal itself. QTRY's 50 ms sampling interval would
        // dominate measurements for small edits.
        auto measure=[&](auto submit){
            const auto revision=client.revision();
            QEventLoop loop;
            QTimer deadline;
            deadline.setSingleShot(true);
            connect(&deadline,&QTimer::timeout,&loop,&QEventLoop::quit);
            connect(&client,&PaintCoreClient::commandCompleted,&loop,[&]{
                if(client.revision()>revision && !client.layerEditBusy()) loop.quit();
            });
            deadline.start(5000);
            QElapsedTimer timer;timer.start();
            submit();
            if(client.revision()==revision || client.layerEditBusy())loop.exec();
            return deadline.isActive() && client.revision()>revision ? timer.nsecsElapsed()/1e6 : -1.;
        };
        for(int i=0;i<32;++i)QVERIFY(measure([&]{client.addLayer(QString::number(i));})>=0);
        const auto id=client.activeLayer();
        QJsonArray visibility,undo;
        for(int i=0;i<40;++i){
            auto t=measure([&]{client.setLayerProperties(id,false,1);});
            QVERIFY(t>=0);visibility.append(t);
            t=measure([&]{client.undo();});
            QVERIFY(t>=0);undo.append(t);
        }
        save("worker-latency",{{"visibility_ms",visibility},{"undo_ms",undo}});
    }
    void sustainedPaintingCadence_data(){
        QTest::addColumn<bool>("gpu");QTest::newRow("cpu")<<false;QTest::newRow("gpu")<<true;
    }
    void sustainedPaintingCadence(){
        QFETCH(bool,gpu);qputenv("DRAWVERSE_GPU_COMPOSITION",gpu?"1":"0");
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());client.newDocument(1024,1024);
        QTRY_VERIFY(client.documentWidth()==1024 && !client.layerEditBusy());
        QQuickWindow window;window.resize(640,640);auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({640,640});canvas->setClient(&client);window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("D3D11 comparison required");
        if(gpu)QTRY_VERIFY(canvas->compositionStatistics()["adoptions"].toULongLong()>0);
        else QTRY_COMPARE(client.frameRevision(),client.revision());
        client.setBrushRadius(12);client.setBrushColor(Qt::black);
        QElapsedTimer clock;clock.start();QJsonArray samples;quint64 seen=0;qint64 last=0,maxGap=0;int updates=0;
        const auto sample=[&]{
            const auto revision=gpu?canvas->compositionStatistics()["nodeRevision"].toULongLong():client.frameRevision();
            if(revision!=seen){const auto now=clock.elapsed();if(seen)maxGap=std::max(maxGap,now-last);last=now;seen=revision;++updates;
                samples.append(QJsonObject{{"ms",double(now)},{"display_revision",double(revision)},{"core_revision",double(client.revision())}});}
        };
        const auto undo=client.undoDepth();InputSample input;input.position={100,100};QVERIFY(client.beginStroke(input));
        for(int i=0;i<160;++i){input.position={100.+i*4.,100.+(i%40)*4.};input.timestamp+=8000000;client.strokeTo(input);
            if(qEnvironmentVariableIsSet("DRAWVERSE_PACED_INPUT")){
                QEventLoop loop;
                QTimer::singleShot(8,Qt::PreciseTimer,&loop,&QEventLoop::quit);
                loop.exec();
            }else QTest::qWait(8);
            sample();}
        const auto during=updates;const auto duration=clock.elapsed();client.endStroke();QTRY_COMPARE(client.undoDepth(),undo+1);
        if(gpu)QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision(),15000);
        else QTRY_COMPARE_WITH_TIMEOUT(client.frameRevision(),client.revision(),15000);
        qInfo()<<"cadence"<<(gpu?"gpu":"cpu")<<"updates during stroke"<<during<<"input ms"<<duration<<"maximum delivery gap ms"<<maxGap;
        save(gpu?"cadence-gpu":"cadence-cpu",{{"updates",during},{"input_ms",double(duration)},{"max_delivery_gap_ms",double(maxGap)},{"samples",samples}});
        QVERIFY(client.lastError().isEmpty());QVERIFY(during>1);
    }
    void visibilityResponse_data(){
        QTest::addColumn<bool>("dense");QTest::newRow("sparse")<<false;QTest::newRow("dense")<<true;
    }
    void visibilityResponse(){
        QFETCH(bool,dense);qputenv("DRAWVERSE_GPU_COMPOSITION","1");QTemporaryDir temp;
        const auto prefs=temp.filePath("prefs.ini");
        PaintCoreClient client(nullptr,prefs);QTRY_VERIFY(client.ready() && client.brushLibraryReady());client.newDocument(1024,1024);
        QTRY_VERIFY(client.ready() && client.documentWidth()==1024 && !client.layerEditBusy());client.addLayer("visibility");QTRY_VERIFY(!client.layerEditBusy() && client.layers().size()==2);
        const auto id=client.activeLayer();client.setBrushColor(Qt::red);client.setBrushRadius(9);
        if(dense){client.activateBucket();QVERIFY(client.bucketFill({0,0}));QTRY_VERIFY(!client.layerEditBusy());client.activateBrush();}
        else {const auto depth=client.undoDepth();QVERIFY(client.beginStroke({{42,38},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);}
        // A remote upper layer detects stale intermediate pixels when hiding
        // the middle layer changes the final ping-pong target.
        client.addLayer("remote upper");QTRY_VERIFY(!client.layerEditBusy() && client.layers().size()==3);
        client.setBrushColor(Qt::blue);const auto upperDepth=client.undoDepth();QVERIFY(client.beginStroke({{700,700},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),upperDepth+1);
        QQuickWindow window;window.resize(384,384);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,384});const auto readback=std::make_shared<CompositionReadback>();canvas->observeCompositionReadback(readback);canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();canvas->zoomBy(1/window.devicePixelRatio());
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        if(!software)QTRY_COMPARE(canvas->compositionStatistics()["revision"].toULongLong(),client.revision());
        const auto tables=canvas->compositionStatistics()["pageTableCreates"].toULongLong();
        QJsonArray times;QImage hiddenImage,visibleImage;
        for(int i=0;i<12;++i){
            const bool visible=i%2;const auto previousPacket=client.compositionPacket();const auto revision=client.revision();QElapsedTimer elapsed;elapsed.start();client.setLayerProperties(id,visible,1);
            QTRY_VERIFY(!client.layerEditBusy() && client.revision()>revision);
            if(!software){
                QTRY_COMPARE(canvas->compositionStatistics()["revision"].toULongLong(),client.revision());
                QCOMPARE(canvas->compositionStatistics()["pageTableCreates"].toULongLong(),tables);
                if(!dense){
                    const auto now=client.compositionPacket();QString detail=QString::number(i)+" "+QString::number(canvas->compositionStatistics()["lastDirtyArea"].toULongLong());
                    if(previousPacket && now)for(int n=0;n<now->nodes.size();++n)detail+=" old="+QByteArray(reinterpret_cast<const char*>(&previousPacket->nodes[n]),sizeof(PaintCompositionNode)).toHex()+" new="+QByteArray(reinterpret_cast<const char*>(&now->nodes[n]),sizeof(PaintCompositionNode)).toHex();
                    QVERIFY2(canvas->compositionStatistics()["lastDirtyArea"].toULongLong()<=4096,qPrintable(detail));
                }
            }
            if(!software && i>=10){
                const auto packet=client.compositionPacket();readback->request(*packet);window.update();
                QTRY_VERIFY_WITH_TIMEOUT((window.update(),readback->completed.load()==2),10000);
                std::lock_guard lock(readback->mutex);QCOMPARE(readback->linear.size(),1024*1024*16);double error=0;
                for(int y=0;y<1024;++y)for(int x=0;x<1024;++x){Pixel actual{};std::memcpy(actual.data(),readback->linear.constData()+(y*1024+x)*16,16);const auto expected=reference(*packet,x,y);for(int c=0;c<4;++c){QVERIFY(std::isfinite(actual[c]));error=std::max(error,double(std::abs(actual[c]-expected[c])));}}
                QVERIFY2(error<=2e-5,qPrintable(QString::number(error,'g',12)));
            }
            times.append(double(elapsed.nsecsElapsed())/1e6);
            QTRY_COMPARE(client.frameRevision(),client.revision());
            if(!software){if(visible)visibleImage=window.grabWindow();else hiddenImage=window.grabWindow();}
        }
        if(!software){
            qputenv("DRAWVERSE_GPU_COMPOSITION","0");emit client.frameChanged();
            QSignalSpy frames(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!frames.isEmpty());
            const auto cpuVisible=window.grabWindow();
            if(difference(visibleImage,cpuVisible)>1){const auto report=qEnvironmentVariable("DRAWVERSE_G2_REPORT_DIR");visibleImage.save(report+"/visibility-gpu-"+QString::fromLatin1(QTest::currentDataTag())+".png");cpuVisible.save(report+"/visibility-cpu-"+QString::fromLatin1(QTest::currentDataTag())+".png");qInfo()<<"visibility error"<<difference(visibleImage,cpuVisible)<<"zoom"<<canvas->zoom()<<"DPR"<<window.devicePixelRatio();}
            QVERIFY(difference(visibleImage,cpuVisible)<=1);
            const auto revision=client.revision();client.setLayerProperties(id,false,1);QTRY_VERIFY(!client.layerEditBusy() && client.revision()>revision);
            QTRY_COMPARE(client.frameRevision(),client.revision());frames.clear();window.update();QTRY_VERIFY(!frames.isEmpty());
            QVERIFY(difference(hiddenImage,window.grabWindow())<=1);qputenv("DRAWVERSE_GPU_COMPOSITION","1");
        }
        QVERIFY(client.lastError().isEmpty());save("visibility-"+QString::fromLatin1(QTest::currentDataTag()),{{"passed",true},{"observation_ms",times}});
    }
    void continuousPaintingAndIncrementalUploads(){
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");QTemporaryDir temp;
        // This legacy comparison requests a physical-DPR CPU viewport. Keep the
        // matching viewport GPU path for the independent CPU comparison.
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());client.newDocument(256,192);
        QTRY_VERIFY(client.ready() && client.documentWidth()==256 && !client.layerEditBusy());
        QQuickWindow window;window.resize(512,384);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({512,384});canvas->setClient(&client);
        window.show();window.requestActivate();QVERIFY(QTest::qWaitForWindowActive(&window));canvas->actualSize();canvas->forceActiveFocus();client.setBrushRadius(3);
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        for(int i=0;i<24;++i){
            QVERIFY(window.isActive());
            const auto undo=client.undoDepth();client.setBrushColor(QColor::fromHsv((i*53)%360,220,220));
            const auto position=(canvas->documentRect().topLeft()+QPointF(14+(i%6)*36,14+(i/6)*42)).toPoint();
            QTest::mousePress(&window,Qt::LeftButton,Qt::NoModifier,position);QVERIFY(client.drawing());QTest::mouseMove(&window,position+QPoint(2,1));QTest::mouseRelease(&window,Qt::LeftButton,Qt::NoModifier,position+QPoint(2,1));
            save("stroke-last-input",{{"index",i},{"undo_before",undo},{"revision",double(client.revision())},{"drawing",client.drawing()},{"error",client.lastError()},{"zoom",canvas->zoom()},{"x",position.x()},{"y",position.y()},{"active",window.isActive()},{"history_limit",client.historyLimit()}});
            QTRY_COMPARE(client.undoDepth(),undo+1);
        }
        if(!software)QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision(),15000);
        const auto before=canvas->compositionStatistics();
        for(int i=0;i<8;++i){QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());}
        QCOMPARE(canvas->compositionStatistics()["uploads"],before["uploads"]);QCOMPARE(canvas->compositionStatistics()["passes"],before["passes"]);
        const auto undo=client.undoDepth();client.setBrushColor(Qt::red);
        const auto at=(canvas->documentRect().topLeft()+QPointF(20,20)).toPoint();
        QTest::mousePress(&window,Qt::LeftButton,Qt::NoModifier,at);QTest::mouseRelease(&window,Qt::LeftButton,Qt::NoModifier,at);QTRY_COMPARE(client.undoDepth(),undo+1);
        if(!software){
            QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision(),15000);
            QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong()-before["uploads"].toULongLong(),1);
            for(const auto key:{"pageTableCreates","parameterBufferCreates","bindingCreates","pipelineCreates"})
                QCOMPARE(canvas->compositionStatistics()[key],before[key]);
            QVERIFY(canvas->compositionStatistics()["lastDirtyArea"].toULongLong()>0);
            QVERIFY(canvas->compositionStatistics()["lastDirtyArea"].toULongLong()<=4096);
        }
        QCOMPARE(client.undoDepth(),25);QTRY_COMPARE(client.frameRevision(),client.revision());
        QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());const auto gpu=window.grabWindow();
        qputenv("DRAWVERSE_GPU_COMPOSITION","0");emit client.frameChanged();swapped.clear();window.update();QTRY_VERIFY(!swapped.isEmpty());const auto cpu=window.grabWindow();
        const auto maximum=difference(gpu,cpu);
        if(maximum>1){gpu.save("artifacts/canvas-fixes-continuous-gpu.png");cpu.save("artifacts/canvas-fixes-continuous-cpu.png");int count=0;for(int y=0;y<gpu.height();++y)for(int x=0;x<gpu.width();++x)if(gpu.pixel(x,y)!=cpu.pixel(x,y)){if(count<5)qInfo()<<"difference at"<<QPoint(x,y)<<gpu.pixelColor(x,y)<<cpu.pixelColor(x,y);++count;}qInfo()<<"window difference"<<maximum<<"pixels"<<count<<"zoom"<<canvas->zoom()<<"region"<<client.frameRegion()<<"size"<<client.frame().size();}
        QVERIFY(maximum<=1);QCOMPARE(canvas->compositionStatistics()["testReadbacks"].toInt(),0);
        auto data=QJsonObject::fromVariantMap(canvas->compositionStatistics());data["passed"]=true;data["strokes"]=25;data["window_error"]=difference(gpu,cpu);save("continuous",data);
    }
    void nonNormalTransformUsesCpuFrame_data(){
        QTest::addColumn<bool>("grouped");QTest::newRow("root-blend")<<false;QTest::newRow("group-closure")<<true;
        QTest::newRow("child-fixed")<<true;QTest::newRow("child-warp")<<true;
        QTest::newRow("selected-rect")<<true;QTest::newRow("selected-warp")<<true;QTest::newRow("selected")<<true;QTest::newRow("linked")<<false;QTest::newRow("multi")<<true;QTest::newRow("multi-warp")<<true;
    }
    void nonNormalTransformUsesCpuFrame(){
        QFETCH(bool,grouped);
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());const auto generation=client.generation();client.newDocument(128,96);
        QTRY_VERIFY(client.generation()!=generation && !client.layerEditBusy());client.addLayer("blend transform");QTRY_VERIFY(client.layers().size()==2 && !client.layerEditBusy());
        client.setBrushColor(Qt::red);client.setBrushRadius(12);auto depth=client.undoDepth();QVERIFY(client.beginStroke({{38,34},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
        auto revision=client.revision();QVERIFY(client.setLayerBlend(client.activeLayer(),3));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
        const auto target=client.activeLayer();
        const QByteArray tag=QTest::currentDataTag();const bool selected=tag.startsWith("selected");const bool child=tag.startsWith("child") || selected;
        const bool multi=tag.startsWith("multi");
        if(child || multi || tag=="linked"){
            QVERIFY(client.addMask(target));QTRY_VERIFY(client.activeLayer()!=target && !client.layerEditBusy());
            const auto mask=client.activeLayer();client.setBrushColor(Qt::black);client.setBrushRadius(7);
            depth=client.undoDepth();QVERIFY(client.beginStroke({{40,35},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
            if(child){revision=client.revision();QVERIFY(client.setMaskLinked(mask,false));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());}
            client.selectLayer(target);QTRY_VERIFY(client.activeLayer()==target && !client.layerEditBusy());
        }
        if(multi){
            client.addLayer("second");QTRY_VERIFY(client.activeLayer()!=target && !client.layerEditBusy());
            client.setBrushColor(Qt::blue);client.setBrushRadius(9);depth=client.undoDepth();
            QVERIFY(client.beginStroke({{67,56},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
            client.selectLayers(target,Qt::ControlModifier);QTRY_COMPARE(client.selectedLayers().size(),2);QTRY_VERIFY(!client.layerEditBusy());
            revision=client.revision();QVERIFY(client.groupSelectedLayers("multi"));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
        }else if(grouped){revision=client.revision();QVERIFY(client.groupLayer(client.activeLayer(),"single raster folder"));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());}
        if(child){client.selectLayer(target);QTRY_VERIFY(client.activeLayer()==target && !client.layerEditBusy());}
        if(selected){
            if(tag=="selected-rect"){QVERIFY(client.editSelection(QRectF(31,23,17,24),0,0));}
            else{client.setSelectionFeather(3);QVERIFY(client.editSelectionPath({{32,22},{54,28},{40,48},{30,42}},0,false));}
            QTRY_VERIFY(client.selectionEnabled() && !client.layerEditBusy());
        }
        QQuickWindow window;window.resize(384,288);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,288});canvas->setClient(&client);canvas->setAcceptedMouseButtons(Qt::NoButton);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        QTRY_VERIFY(client.frameRevision()==client.revision() && client.frameRegion()==canvas->prefetchedDocumentRect() && client.frame().size()==requestedPixels(*canvas,window));const auto original=client.frame();depth=client.undoDepth();
        if(!software)QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision());
        const bool accelerated=!software && canvas->compositionStatistics()["preciseTransform"].toInt()>0;
        const auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();
        QVERIFY(client.beginTransform());QTRY_VERIFY(client.transformActive() && !client.transformBusy());
        QVERIFY(!client.residentPreview());
        auto points=client.transformPoints();for(int i=0;i<16;++i)points[i]=points[i].toPointF()+QPointF(18,9);
        const bool warp=tag.endsWith("warp");if(warp)points[5]=points[5].toPointF()+QPointF(6,-3);
        revision=client.revision();
        const bool deferred=accelerated && (multi || warp || tag=="group-closure");
        const auto restoreReference=qScopeGuard([]{qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");qputenv("DRAWVERSE_GPU_COMPOSITION","1");});
        if(deferred)qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","0");
        QVERIFY(client.updateTransform(points,warp,2));
        if(deferred){
            QVERIFY(client.compositionPacket() && client.compositionPacket()->transform);
            QTRY_COMPARE(canvas->compositionStatistics()["nodeGeometry"].toULongLong(),client.compositionPacket()->geometrySequence);
            if(multi){
                const auto reuses=canvas->compositionStatistics()["geometryReuses"].toULongLong();
                for(auto &point:points)point=point.toPointF()+QPointF(-3,2);
                QVERIFY(client.updateTransform(points,warp,2));
                QTRY_COMPARE(canvas->compositionStatistics()["nodeGeometry"].toULongLong(),client.compositionPacket()->geometrySequence);
                QVERIFY(canvas->compositionStatistics()["geometryReuses"].toULongLong()>reuses);
            }
            QCOMPARE(client.revision(),revision);
            qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");
            QVERIFY(client.checkpointTransform());
            QTRY_VERIFY(!client.transformBusy());
        }
        QTRY_VERIFY(client.revision()>revision && client.frameRevision()==client.revision());
        QVERIFY(client.frame()!=original);
        if(accelerated){
            QVERIFY(client.compositionPacket() && client.compositionPacket()->transform);
            if(selected)QVERIFY(!client.compositionPacket()->selectionAlpha.isEmpty());
            if(multi || tag=="linked"){
                QVERIFY(client.compositionPacket()->movingMask);
                QCOMPARE(client.compositionPacket()->parts.size(),multi?2:1);
            }
            QTRY_COMPARE(canvas->compositionStatistics()["nodeGeometry"].toULongLong(),client.compositionPacket()->geometrySequence);
            QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),uploads);
        }else QVERIFY(!client.compositionPacket());
        QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());const auto shown=window.grabWindow();
        qputenv("DRAWVERSE_GPU_COMPOSITION","0");emit client.frameChanged();swapped.clear();window.update();QTRY_VERIFY(!swapped.isEmpty());QVERIFY(difference(shown,window.grabWindow())<=1);
        QVERIFY(client.finishTransform(true));QTRY_VERIFY(!client.transformActive() && !client.transformBusy());QCOMPARE(client.undoDepth(),depth+1);
        client.undo();QTRY_COMPARE(client.undoDepth(),depth);QTRY_COMPARE(client.frameRevision(),client.revision());QCOMPARE(client.frame(),original);
        save("non-normal-transform-"+QString::fromLatin1(QTest::currentDataTag()),{{"passed",true},{"cpu_fallback",!accelerated}});
    }
    void rootBlendAndFixedMask_data(){
        QTest::addColumn<int>("mode");QTest::addColumn<bool>("fixed");
        for(int mode=0;mode<27;++mode)if(mode!=1)for(bool fixed:{false,true})
            QTest::newRow(qPrintable(QString("mode-%1-%2").arg(mode).arg(fixed?"fixed-white-lod1":"linked-transparent")))<<mode<<fixed;
    }
    void rootBlendAndFixedMask(){
        QFETCH(int,mode);QFETCH(bool,fixed);qputenv("DRAWVERSE_GPU_COMPOSITION","1");
        QTemporaryDir temp;
        // Preserve this matrix's explicit viewport/LOD contract.
        PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        const auto generation=client.generation();if(fixed)client.newDocument(96,64);else client.newTransparentDocument(96,64);
        QTRY_VERIFY(client.generation()!=generation && client.documentWidth()==96 && !client.layerEditBusy());
        client.setBrushColor(QColor("#32b366"));client.setBrushRadius(23);client.setBrushOpacity(.73);
        auto depth=client.undoDepth();QVERIFY(client.beginStroke({{39,30},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
        client.addLayer("G4 blend");QTRY_VERIFY(client.layers().size()==2 && !client.layerEditBusy());const auto target=client.activeLayer();
        client.setBrushColor(QColor("#e61999"));client.setBrushRadius(26);client.setBrushOpacity(.81);
        depth=client.undoDepth();QVERIFY(client.beginStroke({{48,34},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
        QVERIFY(client.addMask(target));QTRY_VERIFY(client.layers().size()==3 && !client.layerEditBusy());const auto mask=client.activeLayer();
        client.setBrushColor(Qt::black);client.setBrushRadius(17);client.setBrushOpacity(.8);
        depth=client.undoDepth();QVERIFY(client.beginStroke({{43,32},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
        auto revision=client.revision();client.setLayerProperties(mask,true,.63);QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
        if(fixed){revision=client.revision();QVERIFY(client.setMaskLinked(mask,false));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());}
        revision=client.revision();QVERIFY(client.moveLayer(target,-7,3));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
        revision=client.revision();QVERIFY(client.setLayerFill(target,.71));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
        revision=client.revision();client.setLayerProperties(target,true,.61);QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
        if(mode){revision=client.revision();QVERIFY(client.setLayerBlend(target,mode));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());}
        QQuickWindow window;window.resize(384,288);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,288});
        auto readback=std::make_shared<CompositionReadback>();canvas->observeCompositionReadback(readback);canvas->setClient(&client);canvas->setAcceptedMouseButtons(Qt::NoButton);
        window.show();window.requestActivate();QVERIFY(QTest::qWaitForWindowActive(&window));canvas->actualSize();
        const auto state=qScopeGuard([&]{save("blend-state-"+QString::fromLatin1(QTest::currentDataTag()),{{"active",window.isActive()},{"drawing",client.drawing()},{"busy",client.layerEditBusy()},{"revision",double(client.revision())},{"error",client.lastError()},{"zoom",canvas->zoom()}});});
        if(fixed){const auto zoom=.5/window.devicePixelRatio();canvas->setSize({64+96*zoom,64+64*zoom});canvas->fitToView();QTRY_VERIFY(qAbs(canvas->zoom()-zoom)<1e-9);}
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        QTRY_VERIFY(client.frameRevision()==client.revision() && client.frameRegion()==canvas->prefetchedDocumentRect() && client.frame().size()==requestedPixels(*canvas,window));
        if(software){save("blend-"+QString::fromLatin1(QTest::currentDataTag()),{{"passed",true},{"cpu_fallback",true}});return;}
        QTRY_VERIFY_WITH_TIMEOUT(client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision(),15000);
        QTRY_VERIFY(client.compositionPacket()->region==canvas->prefetchedDocumentRect() && client.compositionPacket()->pixels==requestedPixels(*canvas,window));
        QTRY_COMPARE(canvas->compositionStatistics()["nodeRequest"].toULongLong(),client.compositionPacket()->info.key.request_id);
        readback->request(*client.compositionPacket());window.update();QTRY_VERIFY((window.update(),readback->completed.load()==2));
        const auto packet=client.compositionPacket();QCOMPARE(packet->lod,fixed?1:0);
        const auto directory=qEnvironmentVariable("DRAWVERSE_G2_REPORT_DIR");QVERIFY(!directory.isEmpty());
        {std::lock_guard lock(readback->mutex);QVERIFY(writeLinearCapture(*packet,readback->linear,QString::fromLatin1(QTest::currentDataTag())));}
        // Parameter-only edits invalidate composition but keep immutable source IDs.
        const auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();
        revision=client.revision();client.setLayerProperties(target,true,.47);QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
        QTRY_COMPARE(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision());
        QTRY_COMPARE(client.frameRevision(),client.revision());
        QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),uploads);
        if(mode==3 && fixed){
            const auto captureDependency=[&](const QString &name){
                if(!QTest::qWaitFor([&]{return client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision() && client.frameRevision()==client.revision();},10000))return false;
                readback->request(*client.compositionPacket());window.update();
                if(!QTest::qWaitFor([&]{window.update();return readback->completed.load()==2;},10000))return false;
                std::lock_guard lock(readback->mutex);return writeLinearCapture(*client.compositionPacket(),readback->linear,name);
            };
            QVERIFY(captureDependency("dependency-opacity"));
            const auto paintDependency=[&](quint64 layer,QColor color){
                client.selectLayer(layer);
                if(!QTest::qWaitFor([&]{return client.activeLayer()==layer && !client.layerEditBusy();},5000))return false;
                client.setBrushColor(color);client.setBrushRadius(3);client.setBrushOpacity(.8);
                const auto undo=client.undoDepth();if(!client.beginStroke({{42,31},1}))return false;client.endStroke();
                return QTest::qWaitFor([&]{return client.undoDepth()==undo+1;},5000);
            };
            auto priorUploads=canvas->compositionStatistics()["uploads"].toULongLong();
            QVERIFY(paintDependency(packet->nodes.front().layer_id,Qt::blue));QVERIFY(captureDependency("dependency-backdrop"));
            auto afterUploads=canvas->compositionStatistics()["uploads"].toULongLong();QVERIFY(afterUploads>priorUploads && afterUploads-priorUploads<=4);
            QVERIFY(canvas->compositionStatistics()["lastDirtyArea"].toULongLong()<=4096);
            priorUploads=afterUploads;
            QVERIFY(paintDependency(mask,Qt::white));QVERIFY(captureDependency("dependency-mask"));
            afterUploads=canvas->compositionStatistics()["uploads"].toULongLong();QVERIFY(afterUploads>priorUploads && afterUploads-priorUploads<=4);
            QVERIFY(canvas->compositionStatistics()["lastDirtyArea"].toULongLong()<=4096);
            revision=client.revision();QVERIFY(client.setLayerBlend(target,13));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
            QVERIFY(captureDependency("dependency-blend"));QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),afterUploads);
        }
        QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());const auto gpu=window.grabWindow();
        qputenv("DRAWVERSE_GPU_COMPOSITION","0");emit client.frameChanged();swapped.clear();window.update();QTRY_VERIFY(!swapped.isEmpty());const auto cpu=window.grabWindow();
        const int error=difference(gpu,cpu);QVERIFY2(error<=1,qPrintable(QString("mode %1 error %2").arg(mode).arg(error)));
        QVERIFY(client.lastError().isEmpty());
        save("blend-"+QString::fromLatin1(QTest::currentDataTag()),{{"passed",true},{"window_error",error},{"parameter_upload_delta",0},{"dependencies_checked",mode==3 && fixed},{"linear_capture",true}});
    }
    void explicitFallback_data(){
        QTest::addColumn<QString>("failure");
        for(const auto *name:{"init","upload","extent","placed-image","group-budget","clipping-budget","operation-budget"})QTest::newRow(name)<<QString::fromLatin1(name);
    }
    void closureFixtures_data(){
        QTest::addColumn<QString>("fixture");
        const QDir dir(qEnvironmentVariable("DRAWVERSE_G4_FIXTURES"));
        const auto files=dir.entryList({"*.ora"},QDir::Files,QDir::Name);
        QVERIFY2(files.size()==85,"Generate the 85 authoritative ORA fixtures before this test");
        for(const auto &file:files)QTest::newRow(qPrintable(file))<<dir.absoluteFilePath(file);
    }
    void closureFixtures(){
        QFETCH(QString,fixture);qputenv("DRAWVERSE_GPU_COMPOSITION","1");
        const auto restore=qScopeGuard([]{qputenv("DRAWVERSE_GPU_COMPOSITION","1");});
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        const auto generation=client.generation();QVERIFY(client.openDocument(QUrl::fromLocalFile(fixture)));
        QTRY_VERIFY_WITH_TIMEOUT(!client.fileBusy() && client.generation()!=generation,10000);QCOMPARE(client.documentWidth(),96);QCOMPARE(client.documentHeight(),64);
        QFile truth(fixture.chopped(4)+".linear");QVERIFY(truth.open(QIODevice::ReadOnly));const auto expected=truth.readAll();QCOMPARE(expected.size(),96*64*16);
        QQuickWindow window;window.resize(384,288);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,288});canvas->setAcceptedMouseButtons(Qt::NoButton);
        auto readback=std::make_shared<CompositionReadback>();canvas->observeCompositionReadback(readback);canvas->setClient(&client);
        window.show();window.requestActivate();QVERIFY(QTest::qWaitForWindowActive(&window));canvas->actualSize();
        const bool lod=fixture.contains("nested-") || fixture.contains("dissolve-");
        if(lod){const auto zoom=.5/window.devicePixelRatio();canvas->setSize({64+96*zoom,64+64*zoom});canvas->fitToView();QTRY_VERIFY(qAbs(canvas->zoom()-zoom)<1e-9);}
        const auto revision=client.revision();const auto depth=client.undoDepth();
        QTRY_VERIFY(client.frameRevision()==revision && client.frameRegion()==canvas->prefetchedDocumentRect() && client.frame().size()==requestedPixels(*canvas,window));
        const auto name=QFileInfo(fixture).completeBaseName();const int actualLod=client.compositionPacket()?client.compositionPacket()->lod:-1;
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software){save("closure-"+name,{{"passed",true},{"cpu_fallback",true}});return;}
        QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["nodeRevision"].toULongLong(),revision,15000);
        QVERIFY2(client.compositionPacket(),qPrintable(client.compositionFallback()));QVERIFY(!client.compositionPacket()->operations.isEmpty());
        readback->request(*client.compositionPacket());window.update();
        QTRY_VERIFY_WITH_TIMEOUT((window.update(),readback->completed.load()==2),10000);
        double error=0;QByteArray actual;
        {std::lock_guard lock(readback->mutex);actual=readback->linear;}
        QCOMPARE(actual.size(),expected.size());
        for(qsizetype i=0;i<actual.size();i+=4){float a,b;std::memcpy(&a,actual.constData()+i,4);std::memcpy(&b,expected.constData()+i,4);QVERIFY(std::isfinite(a));error=std::max(error,double(std::abs(a-b)));}
        QFile capture(qEnvironmentVariable("DRAWVERSE_G2_REPORT_DIR")+"/"+name+".g4truth");QVERIFY(capture.open(QIODevice::WriteOnly));QCOMPARE(capture.write(actual),actual.size());capture.close();
        QVERIFY2(error<=2e-5,qPrintable(QString("%1: %2").arg(name).arg(error,0,'g',12)));
        const auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();window.update();QTest::qWait(60);QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),uploads);
        QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());const auto gpu=window.grabWindow();
        qputenv("DRAWVERSE_GPU_COMPOSITION","0");emit client.frameChanged();swapped.clear();window.update();QTRY_VERIFY(!swapped.isEmpty());const auto cpu=window.grabWindow();
        const auto windowError=difference(gpu,cpu);QVERIFY2(windowError<=1,qPrintable(QString::number(windowError)));
        QCOMPARE(client.revision(),revision);QCOMPARE(client.undoDepth(),depth);QVERIFY(client.lastError().isEmpty());
        save("closure-"+name,{{"passed",true},{"linear_error",error},{"window_error",windowError},{"lod",actualLod},{"stationary_upload_delta",0}});
    }
    void clippingDependencies(){
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        const auto generation=client.generation();QVERIFY(client.openDocument(QUrl::fromLocalFile(qEnvironmentVariable("DRAWVERSE_G4_FIXTURES")+"/nested-base27-clip27-outer27.ora")));
        QTRY_VERIFY(!client.fileBusy() && client.generation()!=generation);
        quint64 outer=0,mask=0,clip=0,background=0;
        for(const auto &entry:client.layers()){const auto row=entry.toMap();const auto id=row["id"].toULongLong(),parent=row["parent"].toULongLong();
            if(row["name"].toString()=="ancestor")outer=id;if(row["name"].toString()=="clip")clip=id;
            if(!parent && !row["group"].toBool() && !row["mask"].toBool())background=id;
        }
        for(const auto &entry:client.layers()){const auto row=entry.toMap();if(row["parent"].toULongLong()==outer && row["mask"].toBool())mask=row["id"].toULongLong();}
        QVERIFY(outer && mask && clip && background);
        QQuickWindow window;window.resize(384,288);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,288});canvas->setAcceptedMouseButtons(Qt::NoButton);
        auto readback=std::make_shared<CompositionReadback>();canvas->observeCompositionReadback(readback);canvas->setClient(&client);window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        int maximum=0,comparison=0;
        const auto compare=[&]{
            ++comparison;QByteArray actual;QImage expected;
            const auto failed=[&](const char *reason){
                auto report=QJsonObject::fromVariantMap(canvas->compositionStatistics());report["reason"]=QString::fromLatin1(reason);report["comparison"]=comparison;report["actualBytes"]=actual.size();report["drawing"]=client.drawing();report["editBusy"]=client.layerEditBusy();
                report["cpu"]=QJsonObject::fromVariantMap(client.frameIdentity());report["cpuWidth"]=client.frame().width();report["cpuHeight"]=client.frame().height();report["maximum"]=maximum;
                if(const auto packet=client.compositionPacket()){
                    report["packetRequest"]=double(packet->info.key.request_id);report["packetRevision"]=double(packet->info.key.revision);report["packetGeometry"]=double(packet->geometrySequence);
                    report["packetWidth"]=packet->pixels.width();report["packetHeight"]=packet->pixels.height();report["preview"]=packet->preview;
                }
                const auto name="clipping-failure-"+QString::number(comparison);save(name,report);
                const auto dir=qEnvironmentVariable("DRAWVERSE_G2_REPORT_DIR");
                if(!dir.isEmpty()){
                    QFile pixels(dir+"/"+name+".rgba8");if(pixels.open(QIODevice::WriteOnly))pixels.write(actual);
                    if(!expected.isNull())expected.save(dir+"/"+name+"-cpu.png");
                }
                qWarning()<<"clipping comparison failed"<<comparison<<reason<<maximum;
                return false;
            };
            if(!QTest::qWaitFor([&]{return client.frameRevision()==client.revision() && client.frameRegion()==canvas->prefetchedDocumentRect() && client.frame().size()==requestedPixels(*canvas,window);},10000))return failed("CPU frame not ready");
            if(software)return true;
            if(!QTest::qWaitFor([&]{return client.compositionPacket() && client.compositionPacket()->region==canvas->prefetchedDocumentRect() && client.compositionPacket()->pixels==requestedPixels(*canvas,window) && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision() && canvas->compositionStatistics()["nodeRequest"].toULongLong()==client.compositionPacket()->info.key.request_id;},10000))return failed("GPU packet not adopted");
            readback->request(*client.compositionPacket());window.update();
            if(!QTest::qWaitFor([&]{window.update();return readback->completed.load()==2;},10000))return failed("GPU readback not ready");
            {std::lock_guard lock(readback->mutex);actual=readback->display;}
            expected=client.frame().convertToFormat(QImage::Format_RGBA8888_Premultiplied);
            if(actual.size()!=expected.width()*expected.height()*4)return failed("different display dimensions");
            for(int y=0;y<expected.height();++y)for(int x=0;x<expected.width()*4;++x)maximum=std::max(maximum,std::abs(int(uchar(actual[y*expected.width()*4+x]))-int(expected.constScanLine(y)[x])));
            return maximum<=1 || failed("display pixel mismatch");
        };
        QVERIFY(compare());auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();auto revision=client.revision();
        client.setLayerProperties(outer,true,.43);QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());QVERIFY(compare());QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),uploads);
        const auto depth=client.undoDepth();
        for(auto id:{background,clip,mask}){
            client.selectLayer(id);QTRY_VERIFY(client.activeLayer()==id && !client.layerEditBusy());client.setBrushColor(id==mask?Qt::black:Qt::blue);client.setBrushRadius(3);
            const auto undo=client.undoDepth();QVERIFY(client.beginStroke({{48,32},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),undo+1);QVERIFY(compare());
            if(!software){const auto next=canvas->compositionStatistics()["uploads"].toULongLong();QVERIFY(next>uploads && next-uploads<=4);uploads=next;QVERIFY(canvas->compositionStatistics()["lastDirtyArea"].toULongLong()<=4096);}
        }
        for(int i=0;i<3;++i){client.undo();QTRY_COMPARE(client.undoDepth(),depth+2-i);QVERIFY(compare());}
        QVERIFY(client.lastError().isEmpty());save("clipping-dependencies",{{"passed",true},{"maximum_display_error",maximum},{"parameter_upload_delta",0},{"cpu_fallback",software}});
    }
    void groupBoundaries_data(){
        QTest::addColumn<int>("innerMode");QTest::addColumn<int>("outerMode");QTest::addColumn<bool>("fixed");
        for(int inner:{0,27})for(int outer:{0,3,27})for(bool fixed:{false,true})
            QTest::newRow(qPrintable(QString("inner-%1-outer-%2-fixed-%3").arg(inner).arg(outer).arg(fixed)))<<inner<<outer<<fixed;
    }
    void groupBoundaries(){
        QFETCH(int,innerMode);QFETCH(int,outerMode);QFETCH(bool,fixed);qputenv("DRAWVERSE_GPU_COMPOSITION","1");
        const auto restore=qScopeGuard([]{qputenv("DRAWVERSE_GPU_COMPOSITION","1");});
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        auto generation=client.generation();if(fixed)client.newDocument(96,64);else client.newTransparentDocument(96,64);
        QTRY_VERIFY(client.generation()!=generation && client.documentWidth()==96 && !client.layerEditBusy());const auto background=client.activeLayer();
        const auto paint=[&](quint64 id,QColor color,QPointF point,int radius){
            client.selectLayer(id);if(!QTest::qWaitFor([&]{return client.activeLayer()==id && !client.layerEditBusy();},5000))return false;
            client.setBrushColor(color);client.setBrushRadius(radius);client.setBrushOpacity(.73);
            const auto depth=client.undoDepth();if(!client.beginStroke({point,1}))return false;client.endStroke();
            return QTest::qWaitFor([&]{return client.undoDepth()==depth+1 && !client.layerEditBusy();},5000);
        };
        const auto mutate=[&](auto action){const auto revision=client.revision();if(!action())return false;
            return QTest::qWaitFor([&]{return client.revision()>revision && !client.layerEditBusy();},5000);};
        QVERIFY(paint(background,QColor("#32b366"),{39,30},23));
        client.addLayer("inside");QTRY_VERIFY(client.layers().size()==2 && !client.layerEditBusy());const auto child=client.activeLayer();
        QVERIFY(paint(child,QColor("#e61999"),{48,34},26));
        QVERIFY(mutate([&]{return client.groupLayer(child,"inner");}));const auto inner=client.activeLayer();
        client.addLayer("top");QTRY_VERIFY(client.layers().size()==4 && !client.layerEditBusy());const auto top=client.activeLayer();
        QVERIFY(paint(top,QColor("#2244ee"),{41,28},19));QVERIFY(mutate([&]{return client.setLayerBlend(top,8);}));
        QVERIFY(mutate([&]{return client.groupLayer(inner,"outer");}));const auto outer=client.activeLayer();
        if(innerMode!=27)QVERIFY(mutate([&]{return client.setLayerBlend(inner,innerMode);}));
        if(outerMode!=27)QVERIFY(mutate([&]{return client.setLayerBlend(outer,outerMode);}));
        for(const auto id:{inner,outer}){
            QVERIFY(mutate([&]{return client.setLayerFill(id,.71);}));
            QVERIFY(mutate([&]{client.setLayerProperties(id,true,.63);return true;}));
        }
        QVERIFY(mutate([&]{return client.addMask(outer);}));const auto mask=client.activeLayer();
        QVERIFY(paint(mask,Qt::black,{43,32},17));
        QVERIFY(mutate([&]{client.setLayerProperties(mask,true,.53);return true;}));
        if(fixed)QVERIFY(mutate([&]{return client.setMaskLinked(mask,false);}));
        QVERIFY(mutate([&]{return client.addMask(child);}));const auto childMask=client.activeLayer();
        QVERIFY(paint(childMask,Qt::black,{55,38},12));
        QQuickWindow window;window.resize(384,288);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,288});
        auto readback=std::make_shared<CompositionReadback>();canvas->observeCompositionReadback(readback);canvas->setClient(&client);canvas->setAcceptedMouseButtons(Qt::NoButton);
        window.show();window.requestActivate();QVERIFY(QTest::qWaitForWindowActive(&window));canvas->actualSize();
        if(fixed){const double zoom=.5/window.devicePixelRatio();canvas->setSize({64+96*zoom,64+64*zoom});canvas->fitToView();QTRY_VERIFY(qAbs(canvas->zoom()-zoom)<1e-9);}
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        QTRY_VERIFY(client.frameRevision()==client.revision() && client.frameRegion()==canvas->prefetchedDocumentRect() && client.frame().size()==requestedPixels(*canvas,window));
        if(software){save("group-"+QString::fromLatin1(QTest::currentDataTag()),{{"passed",true},{"cpu_fallback",true}});return;}
        const auto capture=[&](const QString &suffix){
            if(!QTest::qWaitFor([&]{return client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision() && client.frameRevision()==client.revision();},10000))return false;
            readback->request(*client.compositionPacket());window.update();
            if(!QTest::qWaitFor([&]{window.update();return readback->completed.load()==2;},10000))return false;
            std::lock_guard lock(readback->mutex);return writeGroupCapture(*client.compositionPacket(),readback->linear,QString::fromLatin1(QTest::currentDataTag())+suffix);
        };
        QVERIFY(capture("-initial"));QCOMPARE(client.compositionPacket()->surfaceCount,6);
        auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();
        QVERIFY(mutate([&]{client.setLayerProperties(outer,true,.47);return true;}));QVERIFY(capture("-opacity"));
        QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),uploads);
        if(innerMode==27 && outerMode==27 && fixed){
            QVERIFY(paint(background,Qt::blue,{42,31},3));QVERIFY(capture("-backdrop"));
            auto next=canvas->compositionStatistics()["uploads"].toULongLong();QVERIFY(next>uploads && next-uploads<=4);
            QVERIFY(canvas->compositionStatistics()["lastDirtyArea"].toULongLong()<=4096);uploads=next;
            QVERIFY(paint(mask,Qt::black,{47,29},3));QVERIFY(capture("-mask"));
            next=canvas->compositionStatistics()["uploads"].toULongLong();QVERIFY(next>uploads && next-uploads<=4);
            QVERIFY(canvas->compositionStatistics()["lastDirtyArea"].toULongLong()<=4096);
            QVERIFY(mutate([&]{client.setLayerProperties(outer,false,.47);return true;}));QVERIFY(capture("-hidden"));
            for(const auto &n:client.compositionPacket()->nodes)if(n.layer_id!=background){QVERIFY(!n.visible);QCOMPARE(n.tile_count,0u);}
            QVERIFY(mutate([&]{client.setLayerProperties(outer,true,.47);return true;}));QVERIFY(capture("-reshown"));
        }
        QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());const auto gpu=window.grabWindow();
        qputenv("DRAWVERSE_GPU_COMPOSITION","0");emit client.frameChanged();swapped.clear();window.update();QTRY_VERIFY(!swapped.isEmpty());const auto cpu=window.grabWindow();
        const int error=difference(gpu,cpu);QVERIFY2(error<=1,qPrintable(QString::number(error)));QVERIFY(client.lastError().isEmpty());
        save("group-"+QString::fromLatin1(QTest::currentDataTag()),{{"passed",true},{"window_error",error},{"linear_capture",true},{"parameter_upload_delta",0}});
    }
    void compositionMoveReusesSource_data(){
        QTest::addColumn<bool>("mask");QTest::addColumn<bool>("pick");QTest::addColumn<bool>("commit");QTest::addColumn<bool>("quick");
        QTest::newRow("normal")<<false<<false<<true<<false;
        QTest::newRow("linked-mask")<<true<<false<<true<<false;
        QTest::newRow("fixed-mask-multiply")<<true<<false<<true<<false;
        QTest::newRow("fixed-mask-cancel")<<true<<false<<false<<false;
        QTest::newRow("group-linked-mask")<<true<<false<<true<<false;
        QTest::newRow("group-fixed-mask")<<true<<false<<true<<false;
        QTest::newRow("group-fixed-cancel")<<true<<false<<false<<false;
        QTest::newRow("group-child-fixed-ancestor")<<true<<false<<true<<false;
        QTest::newRow("clip-base-fixed")<<true<<false<<true<<false;
        QTest::newRow("clip-child")<<true<<false<<true<<false;
        QTest::newRow("clip-chain-cancel")<<true<<false<<false<<false;
        QTest::newRow("clip-chain-quick")<<true<<false<<true<<true;
        QTest::newRow("dissolve-fixed")<<true<<false<<true<<false;
        QTest::newRow("hidden-focus")<<false<<true<<true<<false;
        QTest::newRow("pick-confirmed-target")<<false<<true<<true<<false;
        QTest::newRow("cancel")<<true<<false<<false<<false;
        QTest::newRow("quick-release")<<false<<true<<true<<true;
        QTest::newRow("pixels-and-disable-fallback")<<true<<false<<true<<false;
        QTest::newRow("final-transport-fallback")<<false<<false<<true<<false;
    }
    void compositionMoveReusesSource(){
        QFETCH(bool,mask);QFETCH(bool,pick);QFETCH(bool,commit);QFETCH(bool,quick);
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());client.newDocument(128,96);
        QTRY_VERIFY(client.documentWidth()==128 && !client.layerEditBusy());const auto background=client.activeLayer();
        client.addLayer("moving");QTRY_VERIFY(!client.layerEditBusy() && client.activeLayer()!=background);auto target=client.activeLayer();
        client.setBrushColor(Qt::red);client.setBrushRadius(9);InputSample sample;sample.position={36,28};
        const auto depth=client.undoDepth();QVERIFY(client.beginStroke(sample));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
        if(mask){
            QVERIFY(client.addMask(target));QTRY_VERIFY(!client.layerEditBusy() && client.activeLayer()!=target);
            client.setBrushColor(Qt::black);client.setBrushRadius(4);sample.position={33,26};const auto undo=client.undoDepth();
            QVERIFY(client.beginStroke(sample));client.endStroke();QTRY_COMPARE(client.undoDepth(),undo+1);
        }
        if(QByteArray(QTest::currentDataTag()).startsWith("fixed-mask")){
            const auto revision=client.revision();QVERIFY(client.setMaskLinked(client.activeLayer(),false));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
            const auto beforeBlend=client.revision();QVERIFY(client.setLayerBlend(target,3));QTRY_VERIFY(client.revision()>beforeBlend && !client.layerEditBusy());
        }
        if(QByteArray(QTest::currentDataTag()).startsWith("group-")){
            auto revision=client.revision();QVERIFY(client.groupLayer(target,"moving group"));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());const auto group=client.activeLayer();
            revision=client.revision();QVERIFY(client.addMask(group));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());const auto ancestorMask=client.activeLayer();
            client.setBrushColor(Qt::black);client.setBrushRadius(5);const auto undo=client.undoDepth();QVERIFY(client.beginStroke({{39,27},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),undo+1);
            if(QByteArray(QTest::currentDataTag())!="group-linked-mask"){
                revision=client.revision();QVERIFY(client.setMaskLinked(ancestorMask,false));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
            }
            revision=client.revision();client.setLayerProperties(group,true,.67);QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
            if(QByteArray(QTest::currentDataTag())!="group-child-fixed-ancestor")target=group;
        }
        const auto tag=QByteArray(QTest::currentDataTag());quint64 clip=0;
        if(tag.startsWith("clip-") || tag.startsWith("dissolve-")){
            auto revision=client.revision();QVERIFY(client.setMaskLinked(client.activeLayer(),false));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
            if(tag.startsWith("dissolve-")){revision=client.revision();QVERIFY(client.setLayerBlend(target,1));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());}
            else {
                client.addLayer("clipped moving");QTRY_VERIFY(!client.layerEditBusy() && client.activeLayer()!=target);clip=client.activeLayer();
                client.setBrushColor(Qt::blue);client.setBrushRadius(18);const auto undo=client.undoDepth();QVERIFY(client.beginStroke({{38,30},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),undo+1);
                revision=client.revision();QVERIFY(client.setLayerClipping(clip,true));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
                revision=client.revision();QVERIFY(client.setLayerBlend(clip,3));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
                if(tag=="clip-child")target=clip;
            }
        }
        client.setProperty("moveAutoSelect",pick);
        if(tag=="hidden-focus"){
            const auto rev=client.revision();
            client.setLayerProperties(background,false,1.);
            QTRY_VERIFY(client.revision()>rev && !client.layerEditBusy());
        }
        client.selectLayer(pick?background:target);QTRY_VERIFY(client.activeLayer()==(pick?background:target) && !client.layerEditBusy());
        if(tag.startsWith("clip-chain")){
            client.selectLayers(clip,int(Qt::ControlModifier));QTRY_COMPARE(client.selectedLayers().size(),2);
            QTRY_VERIFY(client.activeLayer()==clip && !client.layerEditBusy());
            QVERIFY(client.selectedLayers().contains(QVariant::fromValue<qulonglong>(target)));
            QVERIFY(client.selectedLayers().contains(QVariant::fromValue<qulonglong>(clip)));
        }

        QQuickWindow window;window.resize(384,288);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,288});canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();client.setMoveTool(true);
        QTRY_VERIFY(!client.frame().isNull() && client.frameRevision()==client.revision() && client.frameRegion()==canvas->prefetchedDocumentRect() && client.frame().size()==requestedPixels(*canvas,window));
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        const bool disableDuringEdit=QString::fromLatin1(QTest::currentDataTag())=="pixels-and-disable-fallback";
        const bool finalTransport=QString::fromLatin1(QTest::currentDataTag())=="final-transport-fallback";
        const auto restore=qScopeGuard([]{qunsetenv("DRAWVERSE_COMPOSITION_FAIL");});
        if(!software)QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision(),15000);
        const auto original=client.frame();const auto undo=client.undoDepth();const auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();
        const auto pipelines=canvas->compositionStatistics()["pipelineCreates"].toULongLong();
        QVERIFY(client.beginLayerMove({36,28},pick && tag!="hidden-focus"));client.updateLayerMove({7,4});client.updateLayerMove({19,11});
        if(quick)client.finishLayerMove({23,12},commit);
        if(!quick){
            QTRY_VERIFY(!client.moveObservation()["starting"].toBool());
            if(!software){
                QTRY_VERIFY(client.compositionPacket() && client.compositionPacket()->preview);
                QCOMPARE(client.compositionPacket()->presentationDelta,QPoint(19,11));
                const auto sequence=client.moveSequence();const auto source=client.compositionPacket()->info.key;
                for(const QPoint delta:{QPoint(-8,4),QPoint(),QPoint(23,12)}){
                    client.updateLayerMove(delta);QCOMPARE(client.compositionPacket()->presentationDelta,delta);
                    QCOMPARE(client.moveSequence(),sequence);QCOMPARE(client.compositionPacket()->info.key.revision,source.revision);
                }
                QTRY_COMPARE(canvas->compositionStatistics()["nodeGeometry"].toULongLong(),client.compositionPacket()->geometrySequence);
                QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),uploads);
                QCOMPARE(canvas->compositionStatistics()["pipelineCreates"].toULongLong(),pipelines);
                if(disableDuringEdit || QByteArray(QTest::currentDataTag()).startsWith("fixed-mask") || QByteArray(QTest::currentDataTag()).startsWith("group-") || tag.startsWith("clip-") || tag.startsWith("dissolve-")){
                    QTRY_VERIFY(!client.moveObservation()["dirty"].toBool() && client.moveObservation()["completedSequence"].toULongLong()>=client.moveSequence());
                    QTRY_COMPARE(client.frameRevision(),client.revision());
                    QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());const auto gpu=window.grabWindow();
                    qputenv("DRAWVERSE_GPU_COMPOSITION","0");emit client.frameChanged();swapped.clear();window.update();QTRY_VERIFY(!swapped.isEmpty());
                    const auto cpu=window.grabWindow();QVERIFY2(difference(gpu,cpu)<=1,qPrintable(QString::number(difference(gpu,cpu))));
                    if(!disableDuringEdit){qputenv("DRAWVERSE_GPU_COMPOSITION","1");emit client.frameChanged();
                        QTRY_COMPARE(canvas->compositionStatistics()["nodeGeometry"].toULongLong(),client.compositionPacket()->geometrySequence);}

                }
                // Suppress only the primary request. Overview and close metadata
                // must not retire the source, even if windows keep presenting.
                if(!disableDuringEdit && !finalTransport){canvas->setVisible(false);client.requestViewport(0,{}, {},false);client.requestViewport(1,{0,0,128,96},{128,96});}
            }
            if(finalTransport)qputenv("DRAWVERSE_COMPOSITION_FAIL","transport");
            client.finishLayerMove({23,12},commit);
        }
        QTRY_VERIFY(!client.layerMoveActive() && !client.layerEditBusy());QCOMPARE(client.undoDepth(),undo+(commit?1:0));
        if(!software && !quick && !disableDuringEdit && !finalTransport){
            QTRY_COMPARE(client.frameRevision(1),client.revision());QVERIFY(client.compositionHandoffRevision()>0);
            QVERIFY(client.compositionPacket() && client.compositionPacket()->preview);
            const auto key=client.compositionPacket()->info.key;const auto final=client.compositionHandoffRevision();
            client.compositionPrimaryAdopted(key.document_generation,key.device_epoch,final-1);
            client.compositionPrimaryAdopted(key.document_generation,key.device_epoch+1,final);
            client.compositionPrimaryAdopted(key.document_generation+1,key.device_epoch,final);
            QCOMPARE(client.compositionHandoffRevision(),final);
            canvas->setVisible(true);
        }
        QTRY_VERIFY_WITH_TIMEOUT(client.compositionHandoffRevision()==0,15000);
        QTRY_COMPARE(client.frameRevision(),client.revision());
        if(commit){client.undo();QTRY_COMPARE(client.undoDepth(),undo);QTRY_COMPARE(client.frameRevision(),client.revision());}
        QCOMPARE(client.frame(),original);QVERIFY(client.lastError().isEmpty());
        auto report=QJsonObject::fromVariantMap(canvas->compositionStatistics());report["passed"]=true;report["pick"]=pick;report["quick"]=quick;report["commit"]=commit;
        save("move-"+QString::fromLatin1(QTest::currentDataTag()),report);
    }
    void compositionTransformReusesSource_data(){
        QTest::addColumn<int>("interpolation");QTest::addColumn<int>("shape");QTest::addColumn<bool>("commit");
        for(int k=0;k<6;++k){QTest::newRow(qPrintable(QString("affine-%1").arg(k)))<<k<<0<<true;QTest::newRow(qPrintable(QString("warp-%1").arg(k)))<<k<<1<<true;}
        QTest::newRow("perspective")<<2<<2<<true;
        QTest::newRow("local-undo-redo")<<2<<4<<true;
        QTest::newRow("fold")<<2<<5<<true;
        QTest::newRow("hard-edge-warp")<<2<<7<<true;
        QTest::newRow("dense-affine-1024")<<2<<8<<true;
        QTest::newRow("dense-warp-nearest-1024")<<0<<9<<true;
        for(int k:{2,3,4})QTest::newRow(qPrintable(QString("dense-warp-kernel-%1-1024").arg(k)))<<k<<12<<true;
        QTest::newRow("dense-perspective-auto-1024")<<5<<10<<true;
        QTest::newRow("precision-capability-fallback")<<2<<11<<true;
        QTest::newRow("cancel")<<2<<1<<false;
        QTest::newRow("fast-release")<<2<<3<<true;
    }
    void compositionTransformReusesSource(){
        QFETCH(int,interpolation);QFETCH(int,shape);QFETCH(bool,commit);
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");
        if(shape==11)qputenv("DRAWVERSE_COMPOSITION_FAIL","precision");
        const auto restore=qScopeGuard([]{qunsetenv("DRAWVERSE_COMPOSITION_FAIL");});
        const int side=(shape>=8 && shape<=10) || shape==12?1024:128,height=side==128?96:1024;
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());client.newDocument(side,height);
        QTRY_VERIFY(client.documentWidth()==side && !client.layerEditBusy());client.addLayer("transforming");
        QTRY_VERIFY(!client.layerEditBusy() && client.layers().size()==2);
        if(shape==7 || side==1024){client.activateBucket();client.setBrushColor(Qt::blue);QVERIFY(client.bucketFill({0,0}));QTRY_VERIFY(!client.layerEditBusy());client.activateBrush();}
        client.setBrushColor(QColor("#ea2351"));client.setBrushRadius(13);client.setBrushOpacity(.7);InputSample sample;sample.position={42,38};
        auto depth=client.undoDepth();QVERIFY(client.beginStroke(sample));sample.position={66,51};client.strokeTo(sample);client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);
        if(side==1024){
            const auto path=QUrl::fromLocalFile(temp.filePath("dense-fixture.ora"));QVERIFY(client.saveDocument(path));QTRY_VERIFY(!client.fileBusy());
            const auto generation=client.generation();QVERIFY(client.openDocument(path));QTRY_VERIFY(!client.fileBusy() && client.generation()!=generation);QCOMPARE(client.undoDepth(),0);
            for(const auto &entry:client.layers()){const auto row=entry.toMap();if(row.value("name").toString()=="transforming")client.selectLayer(row.value("id").toULongLong());}
            QTRY_VERIFY(!client.layerEditBusy());
        }
        QQuickWindow window;window.resize(384,288);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,288});canvas->setClient(&client);
        const auto readback=std::make_shared<CompositionReadback>();canvas->observeCompositionReadback(readback);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        QTRY_VERIFY(client.frameRevision()==client.revision() && !client.frame().isNull() && client.frameRegion()==canvas->prefetchedDocumentRect() && client.frame().size()==requestedPixels(*canvas,window));const auto original=client.frame();depth=client.undoDepth();
        if(!software){
            QTRY_VERIFY_WITH_TIMEOUT(canvas->compositionStatistics()["adoptions"].toULongLong()>0 && client.compositionPacket() && canvas->compositionStatistics()["nodeEpoch"].toULongLong()==client.compositionPacket()->info.key.device_epoch,15000);
            QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["nodeRevision"].toULongLong(),client.revision(),15000);
            emit client.frameChanged();
            QTRY_VERIFY(client.compositionPacket()->region==canvas->prefetchedDocumentRect() && client.compositionPacket()->pixels==requestedPixels(*canvas,window));
            QTRY_COMPARE(canvas->compositionStatistics()["nodeRequest"].toULongLong(),client.compositionPacket()->info.key.request_id);
            readback->request(*client.compositionPacket());window.update();QTRY_VERIFY((window.update(),readback->completed.load()==2));
        }
        const auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();
        const auto pipelines=canvas->compositionStatistics()["pipelineCreates"].toULongLong();
        const bool precise=!software && canvas->compositionStatistics()["preciseTransform"].toInt()>0;
        if(shape==11 && !software)QVERIFY(!precise);
        QVERIFY(client.beginTransform());QVERIFY(client.transformPoints().isEmpty());QTRY_VERIFY(client.transformActive() && !client.transformBusy() && client.transformPoints().size()==16);
        if(precise){QVERIFY(client.compositionPacket());QVERIFY(client.compositionPacket()->preview);QVERIFY(client.compositionPacket()->transform);QVERIFY(!client.residentPreview());}
        auto points=client.transformPoints();const auto initial=points;
        for(int i=0;i<16;++i){const auto p=initial[i].toPointF();points[i]=QPointF(p.x()*1.12-p.y()*.17+12.3,p.x()*.13+p.y()*.91-3.1);}
        const bool warp=shape==1 || shape==5 || shape==7 || shape==9 || shape==12;const bool supported=precise;
        if(warp){points[5]=points[5].toPointF()+QPointF(9,-7);points[10]=points[10].toPointF()+QPointF(-8,6);}
        if(shape==5){points[5]=points[5].toPointF()+QPointF(65,35);points[10]=points[10].toPointF()+QPointF(-65,-35);}
        if(shape==2 || shape==10){points[3]=points[3].toPointF()+QPointF(-10,4);points[15]=points[15].toPointF()+QPointF(4,2);}
        const auto sourceRevision=precise?client.compositionPacket()->info.key.revision:0;
        const auto revision=client.revision();QSignalSpy geometryState(&client,&PaintCoreClient::stateChanged);QVERIFY(client.updateTransform(points,warp,interpolation));QCOMPARE(geometryState.count(),0);
        if(supported){
            QVERIFY(client.compositionPacket()->transform);QCOMPARE(client.compositionPacket()->transform->geometry.interpolation,quint32(interpolation));
            QCOMPARE(client.compositionPacket()->info.key.revision,sourceRevision);
        }
        QByteArray previewLinear;
        if(shape!=3){
            QTRY_VERIFY(client.revision()>revision && client.frameRevision()==client.revision());
            if(supported){
                QTRY_COMPARE(canvas->compositionStatistics()["nodeGeometry"].toULongLong(),client.compositionPacket()->geometrySequence);
                QCOMPARE(canvas->compositionStatistics()["uploads"].toULongLong(),uploads);
                QCOMPARE(canvas->compositionStatistics()["pipelineCreates"].toULongLong(),pipelines);
                // A second, different absolute geometry must change real pixels
                // while retaining this window's source/pass dependencies.
                const auto prepared=canvas->compositionStatistics();const auto prior=client.revision();
                for(int i=0;i<16;++i)points[i]=points[i].toPointF()+QPointF(.625,-.375);
                QVERIFY(client.updateTransform(points,warp,interpolation));
                QTRY_VERIFY(client.revision()>prior && client.frameRevision()==client.revision());
                QTRY_COMPARE(canvas->compositionStatistics()["nodeGeometry"].toULongLong(),client.compositionPacket()->geometrySequence);
                const auto reused=canvas->compositionStatistics();
                if(shape<13)QVERIFY(reused["geometryReuses"].toULongLong()>prepared["geometryReuses"].toULongLong());
                if(shape<13)for(const auto *key:{"uploads","pipelineCreates","pageTableCreates","axisCreates","parameterBufferCreates","bindingCreates"})QCOMPARE(reused[key],prepared[key]);
                QTRY_VERIFY((window.update(),readback->completed.load()==2));readback->request(*client.compositionPacket());window.update();
                const bool captured=QTest::qWaitFor([&]{window.update();return readback->completed.load()==2;},2000);
                if(!captured){auto diagnostic=QJsonObject::fromVariantMap(canvas->compositionStatistics());diagnostic["requestedGeometry"]=double(readback->geometry.load());diagnostic["clientGeometry"]=double(client.compositionPacket()->geometrySequence);save("readback-failure-"+QString::fromLatin1(QTest::currentDataTag()),diagnostic);}
                QVERIFY(captured);{std::lock_guard lock(readback->mutex);previewLinear=readback->linear;}
                QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());const auto gpu=window.grabWindow();
                qputenv("DRAWVERSE_GPU_COMPOSITION","0");emit client.frameChanged();swapped.clear();window.update();QTRY_VERIFY(!swapped.isEmpty());const auto cpu=window.grabWindow();
                const int error=difference(gpu,cpu);
                const auto dir=qEnvironmentVariable("DRAWVERSE_G2_REPORT_DIR");if(!dir.isEmpty()){gpu.save(dir+"/transform-"+QTest::currentDataTag()+"-gpu.png");cpu.save(dir+"/transform-"+QTest::currentDataTag()+"-cpu.png");}
                QVERIFY2(error<=1,qPrintable(QString("window error %1").arg(error)));
                qputenv("DRAWVERSE_GPU_COMPOSITION","1");emit client.frameChanged();
                save("transform-pixels-"+QString::fromLatin1(QTest::currentDataTag()),{{"passed",true},{"window_error",error},{"source_upload_delta",0}});
            }
        }
        if(shape==4){
            QVERIFY(client.checkpointTransform());QTRY_VERIFY(!client.transformBusy());client.undo();QTRY_VERIFY(!client.transformBusy() && client.transformPoints()==initial);
            client.redo();QTRY_VERIFY(!client.transformBusy() && client.transformPoints()==points);
            if(!software)QCOMPARE(client.compositionPacket()->transform->geometry.points[0],points[0].toPointF().x());
        }
        QVERIFY(client.finishTransform(commit));QTRY_VERIFY_WITH_TIMEOUT(!client.transformActive() && !client.transformBusy(),15000);
        QTRY_VERIFY_WITH_TIMEOUT(client.compositionHandoffRevision()==0,15000);QTRY_COMPARE(client.frameRevision(),client.revision());
        QCOMPARE(client.undoDepth(),depth+(commit?1:0));
        if(supported && commit && !previewLinear.isEmpty()){
            QTRY_VERIFY(client.compositionPacket() && !client.compositionPacket()->preview && client.compositionPacket()->info.key.revision==client.revision());
            const auto final=client.compositionPacket();QCOMPARE(previewLinear.size(),side*height*16);double error=0;
            for(int y=0;y<height;++y)for(int x=0;x<side;++x){Pixel actual{};std::memcpy(actual.data(),previewLinear.constData()+(y*side+x)*16,16);const auto expected=reference(*final,x,y);for(int c=0;c<4;++c){QVERIFY(std::isfinite(actual[c]));error=std::max(error,double(std::abs(actual[c]-expected[c])));}}
            save("transform-linear-"+QString::fromLatin1(QTest::currentDataTag()),{{"linear_error",error},{"passed",error<=2e-5}});
            QVERIFY2(error<=2e-5,qPrintable(QString("linear error %1").arg(error,0,'g',12)));
        }
        if(commit){client.undo();QTRY_COMPARE(client.undoDepth(),depth);QTRY_COMPARE(client.frameRevision(),client.revision());}
        QCOMPARE(client.frame(),original);QVERIFY(client.lastError().isEmpty());
        save("transform-"+QString::fromLatin1(QTest::currentDataTag()),{{"passed",true},{"software_fallback",software},{"commit",commit},{"precise_capability",precise},{"side",side}});
    }
    void transposedWarpRebuildsIndices() {
        QQuickWindow window;
        window.resize(128,128);
        auto result=std::make_shared<std::atomic_int>(0);
        connect(&window,&QQuickWindow::beforeRendering,&window,[&window,result]{
            if(result->load())return;
            LiquifyPreviewNode node;
            ResidentPreviewFrame frame;
            frame.sourceId=1;
            frame.revision=1;
            frame.documentSize={128,128};
            frame.meshPreview=true;
            for(auto &image:frame.images){
                image=QImage(2,2,QImage::Format_RGBA8888_Premultiplied);
                image.fill(Qt::white);
            }
            for(const quint32 columns:{3u,2u}){
                frame.columns=columns;
                frame.rows=6/columns;
                ++frame.geometrySequence;
                frame.vertices.clear();
                for(quint32 y=0;y<frame.rows;++y)for(quint32 x=0;x<columns;++x)
                    frame.vertices.append({float(x*32),float(y*32),float(x)*.5f,float(y)*.5f});
                if(!node.sync(&window,frame,{0,0,128,128}) ||
                   node.geometry()->indexCount()!=12 || node.geometry()->indexDataAsUInt()[2]!=columns+1){
                    result->store(-1);
                    return;
                }
            }
            result->store(1);
        },Qt::DirectConnection);
        window.show();
        QTRY_COMPARE(result->load(),1);
    }
    void warpMipMatchesFullScan() {
        ResidentPreviewFrame frame;
        frame.meshPreview=true;
        frame.columns=145;
        frame.rows=145;
        const QSize source(2048,1024);
        for(int y=0;y<145;++y)for(int x=0;x<145;++x)
            frame.vertices.append({float(12*x),float(6*y),x/144.f,y/144.f});
        const auto reference=[&](qreal density){
            qreal maximum=0;
            const auto edge=[&](const auto &a,const auto &b){
                const auto texels=std::hypot(qreal(b[2]-a[2])*source.width(),qreal(b[3]-a[3])*source.height());
                if(texels>1e-9)maximum=std::max(maximum,density*std::hypot(qreal(b[0]-a[0]),qreal(b[1]-a[1]))/texels);
            };
            const auto &v=std::as_const(frame.vertices);
            for(int y=0;y<145;++y)for(int x=0;x<145;++x){
                const int at=y*145+x;
                if(x<144)edge(v[at],v[at+1]);
                if(y<144)edge(v[at],v[at+145]);
            }
            return ResidentPreviewTextures::mipLevel(maximum,frame.meshNearest);
        };
        for(int variant=0;variant<4;++variant){
            if(variant==1)frame.vertices.last()[0]+=180;
            if(variant==2)frame.vertices[1][3]=.001f;
            if(variant==3)frame.meshNearest=true;
            for(double density:{.001,.01,.125,.25,.49,.5,.6,1.,2.})
                QCOMPARE(ResidentPreviewTextures::movingMipLevel(frame,source,density),reference(density));
        }
    }
    void adaptiveMipSelection(){
        QCOMPARE(ResidentPreviewTextures::mipLevel(.1),3);
        QCOMPARE(ResidentPreviewTextures::mipLevel(.15),2);
        QCOMPARE(ResidentPreviewTextures::mipLevel(.5),0);
        QCOMPARE(ResidentPreviewTextures::mipLevel(1),0);
        QCOMPARE(ResidentPreviewTextures::mipLevel(3),0);
        QCOMPARE(ResidentPreviewTextures::mipLevel(.1,true),0);
        QCOMPARE(ResidentPreviewTextures::mipLevel(0),0);
    }
    void blurAfterLiquify_data(){
        QTest::addColumn<QSize>("size");
        QTest::newRow("small")<<QSize(512,384);
        QTest::newRow("large")<<QSize(8888,6666);
    }
    void blurAfterLiquify(){
        QFETCH(QSize,size);
        qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","0");
        const auto restore=qScopeGuard([]{qputenv("DRAWVERSE_CPU_DISPLAY_REFERENCE","1");});
        QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("blur-after-liquify.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.newDocument(size.width(),size.height());
        QTRY_VERIFY(client.documentWidth()==size.width() && !client.layerEditBusy());
        QQuickWindow window;window.resize(640,480);
        auto *canvas=new CanvasItem(window.contentItem());
        canvas->setSize({640,480});canvas->setClient(&client);
        auto observed=std::make_shared<CanvasPresentationObservation>();
        canvas->observePresentation(observed);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->fitToView();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("Requires GPU preview");
        if(size.width()>512)client.setBrushRadius(90);
        QVERIFY(client.beginStroke({{220,190},1}));client.strokeTo({{280,190},1});client.endStroke();
        QTRY_VERIFY(client.undoDepth()>0 && !client.drawing());
        QTRY_VERIFY(client.compositionPacket() && observed->snapshot().identity.composition);
        QVERIFY(client.beginLiquify());
        QTRY_VERIFY(!client.liquifyBusy() && observed->snapshot().identity.resident);
        client.setLiquifySize(180);client.setLiquifyStrength(60);
        QVERIFY(client.beginStroke({{250,190},1}));client.strokeTo({{270,220},1});client.endStroke();
        QTRY_VERIFY(!client.liquifyBusy());
        QVERIFY(client.finishLiquify(true));
        QTRY_VERIFY(!client.liquifyActive() && !client.liquifyBusy());
        QTRY_VERIFY(client.compositionPacket() && client.compositionPacket()->info.key.revision==client.revision());
        const auto before=window.grabWindow();
        QVERIFY(!before.isNull());
        QVERIFY(client.beginAdjustment(3));
        QTRY_VERIFY(!client.adjustmentBusy());
        QVERIFY(client.adjustmentGpuPreview());
        QVERIFY(client.updateAdjustmentControls(3,{{"radius",size.width()>512?128:32}}));
        const auto expected=client.compositionPacket()->geometrySequence;
        QTRY_VERIFY(observed->snapshot().identity.composition && observed->snapshot().identity.geometryKey==expected);
        QTRY_VERIFY(window.grabWindow()!=before);
        QVERIFY(client.finishAdjustment(false));
        QTRY_VERIFY(!client.adjustmentActive());
        canvas->setClient(nullptr);QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void boundedToolPreview_data(){
        QTest::addColumn<bool>("liquify");QTest::addColumn<bool>("selected");
        for(bool liquify:{false,true})for(bool selected:{false,true})
            QTest::newRow(qPrintable(QString("%1-%2").arg(liquify?"liquify":"transform",selected?"selected":"whole")))<<liquify<<selected;
    }
    void boundedToolPreview(){
        QFETCH(bool,liquify);QFETCH(bool,selected);QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("bounded-preview.ini"));QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        QVERIFY(client.saveRenderSettings(512,512));
        client.newDocument(9000,128);QTRY_VERIFY(client.documentWidth()==9000 && !client.layerEditBusy());
        if(selected){QVERIFY(client.selectAll());QTRY_VERIFY(client.selectionEnabled() && !client.layerEditBusy());}
        const auto selection=client.selectionSteps();const auto depth=client.undoDepth();
        QQuickWindow window;window.resize(900,300);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({900,300});canvas->setClient(&client);
        auto observed=std::make_shared<CanvasPresentationObservation>();canvas->observePresentation(observed);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->fitToView();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("Requires GPU preview");
        QTRY_VERIFY_WITH_TIMEOUT(client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision(),30000);
        QVERIFY(liquify?client.beginLiquify():client.beginTransform());
        QTRY_VERIFY_WITH_TIMEOUT(liquify?!client.liquifyBusy():client.transformPoints().size()==16 && !client.transformBusy(),30000);
        {
            QTRY_VERIFY_WITH_TIMEOUT(client.residentPreview(),30000);
            if(!liquify)QTRY_VERIFY_WITH_TIMEOUT(client.transformControlsVisible(),30000);
            const auto source=client.residentPreview();QTRY_VERIFY_WITH_TIMEOUT(source->uploads->load()==1,30000);
            int edge=0;const auto measure=[&](const ResidentPreviewAssets &assets){for(const auto &image:assets.images)edge=std::max({edge,image.width(),image.height()});};
            measure(*source);if(source->prepared)measure(*source->prepared);
            if(liquify){QVERIFY(edge<=4096);QCOMPARE(edge,4096);}
            else QVERIFY2(edge>4096,"Ordinary transform retains budgeted native CPU source texels");
            QCOMPARE(client.selectionEnabled(),selected);QCOMPARE(client.selectionSteps(),selection);
            if(!liquify){
                QVERIFY(source->forward && source->meshPreview);QVERIFY(source->prepared || !selected);
                if(source->prepared)QCOMPARE(source->prepared->uploads->load(),quint64(1));
                const auto revision=client.revision();const auto pixels=canvas->compositionStatistics()["composedPixels"];
                const auto moving=selected?source->prepared:std::static_pointer_cast<const ResidentPreviewAssets>(source);
                const auto uploaded=moving->uploadedTextureBytes->load();QVERIFY(moving->sourceMip->load()>0);
                QVERIFY(uploaded<quint64(moving->images[0].sizeInBytes()));
                const auto initial=client.transformPoints();auto latest=initial;
                for(int i=0;i<32;++i){latest=initial;for(auto &point:latest)point=point.toPointF()+QPointF(8+i,4);QVERIFY(client.updateTransform(latest,false,2));}
                QTest::qWait(150);QCOMPARE(client.revision(),revision);QVERIFY(client.selectionEnabled()==selected);
                const auto frame=client.residentPreview();QVERIFY(frame->geometrySequence>source->geometrySequence);
                QCOMPARE(frame->sourceId,selected?source->prepared->sourceId:source->sourceId);
                const auto assets=selected?source->prepared:std::static_pointer_cast<const ResidentPreviewAssets>(source);
                for(int i=0;i<3;++i)QCOMPARE(frame->images[i].cacheKey(),assets->images[i].cacheKey());
                QCOMPARE(frame->uploads->load(),quint64(1));QCOMPARE(frame->uploadedTextureBytes->load(),uploaded);QCOMPARE(canvas->compositionStatistics()["composedPixels"],pixels);
                QTRY_VERIFY(observed->snapshot().identity.resident);
                const auto smallMip=frame->sourceMip->load();canvas->actualSize();
                QTRY_COMPARE_WITH_TIMEOUT(frame->sourceMip->load(),quint32(0),15000);
                QTRY_VERIFY(frame->uploadedTextureBytes->load()>uploaded);
                const auto nativeBytes=frame->uploadedTextureBytes->load();const auto nativeUploads=frame->uploads->load();
                canvas->fitToView();QTRY_COMPARE(frame->sourceMip->load(),smallMip);QTest::qWait(100);
                QCOMPARE(frame->uploadedTextureBytes->load(),nativeBytes);QCOMPARE(frame->uploads->load(),nativeUploads);
            }
        }
        QVERIFY(liquify?client.finishLiquify(false):client.finishTransform(false));
        QTRY_VERIFY_WITH_TIMEOUT(liquify?!client.liquifyActive() && !client.liquifyBusy():!client.transformActive() && !client.transformBusy(),30000);
        QCOMPARE(client.selectionSteps(),selection);QCOMPARE(client.undoDepth(),depth);QVERIFY2(client.lastError().isEmpty(),qPrintable(client.lastError()));
        canvas->setClient(nullptr);QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void cachedTransformGeometrySession_data(){
        QTest::addColumn<bool>("selected");QTest::addColumn<bool>("warp");QTest::addColumn<int>("close");QTest::addColumn<QSize>("documentSize");
        for(bool selected:{false,true})for(bool warp:{false,true})for(int close=0;close<5;++close)
            QTest::newRow(qPrintable(QString("%1-%2-%3").arg(selected?"selected":"whole",warp?"warp":"affine").arg(close)))<<selected<<warp<<close<<QSize(2048,1024);
        QTest::newRow("large-selected-cancel")<<true<<false<<0<<QSize(8888,5000);
    }
    void cachedTransformGeometrySession(){
        QFETCH(bool,selected);QFETCH(bool,warp);QFETCH(int,close);QFETCH(QSize,documentSize);QTemporaryDir temp;
        PaintCoreClient client(nullptr,temp.filePath("cached-session.ini"));QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        client.setLongTaskDelay(0);bool sawProgress=false;
        connect(&client,&PaintCoreClient::computationProgressChanged,this,[&]{sawProgress|=client.longTaskVisible();});
        client.newDocument(documentSize.width(),documentSize.height());QTRY_VERIFY(client.documentWidth()==documentSize.width() && !client.layerEditBusy());
        client.addLayer("blue");QTRY_VERIFY(client.layers().size()==2 && !client.layerEditBusy());
        client.setBrushColor(Qt::blue);client.setBrushRadius(12);InputSample sample;sample.position={200,200};
        const auto emptyDepth=client.undoDepth();QVERIFY(client.beginStroke(sample));client.endStroke();QTRY_COMPARE(client.undoDepth(),emptyDepth+1);
        if(selected){client.setSelectionFeather(3);QVERIFY(client.editSelectionPath({QPointF(150,150),QPointF(260,150),QPointF(260,260),QPointF(150,260)},0,false));QTRY_VERIFY(client.selectionEnabled() && !client.layerEditBusy());}
        QQuickWindow window;window.resize(800,500);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({800,500});canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->fitToView();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("Cached geometry requires GPU display");
        QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision());
        const auto rendered=[&]{client.requestViewport(0,{0,0,2048,1024},{1024,512});return client.frameRevision()==client.revision() && client.frame().size()==QSize(1024,512) && client.frameRegion()==QRectF(0,0,2048,1024);};
        client.setCpuSamplingRequired(true);QTRY_VERIFY(rendered());client.setCpuSamplingRequired(false);const auto original=client.frame();const auto selection=client.selectionSteps();const auto depth=client.undoDepth();
        QVERIFY(client.beginTransform());QTRY_VERIFY_WITH_TIMEOUT(client.residentPreview() && client.residentPreview()->meshPreview && !client.transformBusy(),30000);
        QTest::qWait(80);const auto initial=client.transformPoints();auto warm=initial;for(auto &point:warm)point=point.toPointF()+QPointF(20,12);QVERIFY(client.updateTransform(warm,warp,2));const auto source=client.residentPreview();const auto revision=client.revision();
        auto latest=initial;
        for(int i=0;i<96;++i){latest=initial;for(auto &point:latest)point=point.toPointF()+QPointF(30+i/2,12);
            if(warp)latest[5]=latest[5].toPointF()+QPointF(6,-4);
            QVERIFY(client.updateTransform(latest,warp,2));QTest::qWait(1);QCOMPARE(client.transformPoints(),latest);}
        QCOMPARE(client.revision(),revision);QCOMPARE(client.residentPreview()->images[0].cacheKey(),source->images[0].cacheKey());
        const auto sameFrame=client.residentPreview();
        QVERIFY(client.updateTransform(latest,warp,2));
        QVERIFY(client.residentPreview()==sameFrame);
        auto invalid=latest;invalid[0]=invalid[3];QVERIFY(!client.updateTransform(invalid,false,2));QCOMPARE(client.transformPoints(),latest);
        if(close==2){
            QVERIFY(client.checkpointTransform());QTRY_VERIFY(!client.transformBusy());QVERIFY(client.revision()>revision);
            client.undo();QTRY_VERIFY(!client.transformBusy() && client.transformPoints()==initial);
            client.redo();QTRY_VERIFY(!client.transformBusy() && client.transformPoints()==latest);
            // Undo also checkpoints an unfinished local drag, preserving its redo.
            auto newer=latest;for(auto &point:newer)point=point.toPointF()+QPointF(7,0);
            QVERIFY(client.updateTransform(newer,warp,2));client.undo();QTRY_VERIFY(!client.transformBusy() && client.transformPoints()==latest);
            client.redo();QTRY_VERIFY(!client.transformBusy() && client.transformPoints()==newer);latest=newer;
        }
        if(close==3){client.setCpuSamplingRequired(true);QTRY_VERIFY(client.revision()>revision);QTRY_VERIFY(!client.transformBusy());QCOMPARE(client.transformPoints(),latest);
            // Deferred transform sessions intentionally suspend CPU frames.
            // Until confirmation, a sampler must refuse the stale original.
            QVERIFY(!client.sampleDocumentPixel(277,212).isValid());client.setCpuSamplingRequired(false);}
        if(close==4){client.setResidentGpuPreviewAvailable(false);QTRY_VERIFY(client.revision()>revision);QCOMPARE(client.transformPoints(),latest);}
        const bool commit=close!=0;
        if(!commit){QVERIFY(client.checkpointTransform());QTRY_VERIFY(!client.transformBusy());QTest::qWait(80);}
        QVERIFY(!sawProgress);
        const auto beforeCancel=client.residentPreview();QElapsedTimer closingClock;closingClock.start();
        QVERIFY(client.finishTransform(commit));const auto closeCallMs=closingClock.nsecsElapsed()/1e6;
        if(!commit){
            // This must be true synchronously, before any actor acknowledgement.
            QVERIFY(!client.transformControlsVisible());QVERIFY(!client.updateTransform(latest,warp,2));
            const auto restored=client.residentPreview();QVERIFY(restored);
            QVERIFY(QLineF(QPointF(restored->vertices.front()[0],restored->vertices.front()[1]),initial[0].toPointF()).length()<.01);
            QCOMPARE(restored->sourceId,selected?beforeCancel->prepared->sourceId:beforeCancel->sourceId);
        }
        QTRY_VERIFY_WITH_TIMEOUT(!client.transformActive() && !client.transformBusy() && !client.residentPreview(),15000);
        QTRY_VERIFY(rendered());QCOMPARE(client.undoDepth(),depth+(commit?1:0));
        if(!commit){QVERIFY(!sawProgress);qInfo()<<"cancel cached restore call/final frame ms"<<closeCallMs<<closingClock.elapsed()<<"document"<<documentSize;}
        if(close==3){const auto picked=client.sampleDocumentPixel(277,212);QVERIFY(picked.isValid() && picked.blue()>200 && picked.red()<50);}
        if(commit){QVERIFY(client.frame()!=original);client.undo();QTRY_COMPARE(client.undoDepth(),depth);QTRY_VERIFY(rendered());}
        QCOMPARE(client.frame(),original);QCOMPARE(client.selectionSteps(),selection);QVERIFY2(client.lastError().isEmpty(),qPrintable(client.lastError()));
        canvas->setClient(nullptr);QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE_WITH_TIMEOUT(stopped.size(),1,15000);
    }
    void actualTransformEntryAcceptsEarlyDrag(){
        const auto path=qEnvironmentVariable("DRAWVERSE_TRANSFORM_QUALITY_IMAGE");
        if(path.isEmpty())QSKIP("Set DRAWVERSE_TRANSFORM_QUALITY_IMAGE to diagnose cold transform entry");
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("entry.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        const auto generation=client.generation();QVERIFY(client.openDocument(QUrl::fromLocalFile(path)));
        QTRY_VERIFY_WITH_TIMEOUT(!client.fileBusy() && client.generation()!=generation,30000);
        QQuickWindow window;window.resize(1000,600);
        auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({1000,600});canvas->setClient(&client);
        auto observed=std::make_shared<CanvasPresentationObservation>();canvas->observePresentation(observed);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->fitToView();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("Requires GPU resident display");
        QTRY_VERIFY(canvas->compositionStatistics()["maxTextureEdge"].toInt()>0);
        QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision());
        const bool traceEntry=qEnvironmentVariableIntValue("DRAWVERSE_TRANSFORM_ENTRY_TRACE")!=0;
        if(traceEntry)InteractionTrace::start(true);
        QElapsedTimer elapsed;elapsed.start();QVERIFY(client.beginTransform());
        while(client.transformPoints().size()!=16 && elapsed.elapsed()<30000)QTest::qWait(1);
        QCOMPARE(client.transformPoints().size(),16);const auto controlsMs=elapsed.elapsed();
        const auto initial=client.transformPoints();QVariantList latest;
        int updates=0;const bool pendingAtFirstInput=!client.residentPreview();
        do {
            latest=initial;for(auto &point:latest)point=point.toPointF()+QPointF(20+updates,10);
            QVERIFY(client.updateTransform(latest,false,2));++updates;QTest::qWait(1);
        }while(!client.residentPreview() && elapsed.elapsed()<30000);
        QVERIFY(client.residentPreview());const auto assetsMs=elapsed.elapsed();
        QVERIFY(client.residentPreview()->meshPreview);QVERIFY(client.residentPreview()->fullResolution);QCOMPARE(client.transformPoints(),latest);
        // The first delivered source must already use the newest drag, even if
        // the actor changed revision while the immutable texture was encoded.
        const auto frame=client.residentPreview();QVERIFY(frame->geometrySequence>0);
        const auto expected=latest[0].toPointF();
        QVERIFY(QLineF(QPointF(frame->vertices.front()[0],frame->vertices.front()[1]),expected).length()<.01);
        QTRY_VERIFY_WITH_TIMEOUT(frame->uploads->load()==1,30000);const auto uploadMs=elapsed.elapsed();
        QTRY_VERIFY_WITH_TIMEOUT(observed->snapshot().identity.resident && QLineF(observed->snapshot().identity.firstVertex,expected).length()<.01,30000);
        const auto nodeMs=elapsed.elapsed();
        if(traceEntry)save("actual-transform-entry-trace",{{"events",InteractionTrace::finish()}});
        qInfo()<<"transform entry controls/assets/upload/node ms"<<controlsMs<<assetsMs<<uploadMs<<nodeMs<<"early updates"<<updates<<"pending at first input"<<pendingAtFirstInput;
        save("actual-transform-entry",{{"controls_ms",double(controlsMs)},{"assets_ms",double(assetsMs)},
            {"upload_ms",double(uploadMs)},{"node_ms",double(nodeMs)},{"updates",updates},{"pending_at_first_input",pendingAtFirstInput}});
        QVERIFY(client.finishTransform(false));QTRY_VERIFY_WITH_TIMEOUT(!client.transformActive() && !client.transformBusy(),30000);
        QTRY_VERIFY_WITH_TIMEOUT(!client.residentPreview(),30000);QCOMPARE(client.undoDepth(),0);QVERIFY(client.lastError().isEmpty());
        canvas->setClient(nullptr);QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void largeCanvasTransformLimits_data(){
        QTest::addColumn<bool>("selected");QTest::addColumn<bool>("content");QTest::addColumn<bool>("warp");
        QTest::newRow("white-full-mesh")<<false<<false<<false;
        QTest::newRow("white-lasso")<<true<<false<<false;
        QTest::newRow("content-lasso-warp")<<true<<true<<true;
        QTest::newRow("small-content-affine")<<false<<true<<false;
        QTest::newRow("small-content-warp")<<false<<true<<true;
        QTest::newRow("small-content-lasso-affine")<<true<<true<<false;
    }
    void largeCanvasTransformLimits(){
        QFETCH(bool,selected);QFETCH(bool,content);QFETCH(bool,warp);
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("large-transform.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());const auto generation=client.generation();
        client.newDocument(8888,5000);QTRY_VERIFY(client.generation()!=generation && !client.layerEditBusy());
        if(content){client.addLayer("content");QTRY_VERIFY(!client.layerEditBusy() && client.layers().size()==2);
            client.setBrushColor(Qt::blue);client.setBrushRadius(24);InputSample sample;sample.position={200,200};
            const auto depth=client.undoDepth();QVERIFY(client.beginStroke(sample));client.endStroke();QTRY_COMPARE(client.undoDepth(),depth+1);}
        if(selected){client.setSelectionFeather(4);QVERIFY(client.editSelectionPath({{120,120},{320,140},{300,320},{140,300}},0,false));
            QTRY_VERIFY(!client.layerEditBusy() && client.selectionEnabled());}
        const auto depth=client.undoDepth();const auto selection=client.selectionSteps();
        QQuickWindow window;window.setColor(QColor("#202020"));window.resize(1000,600);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({1000,600});canvas->setClient(&client);
        auto observed=std::make_shared<CanvasPresentationObservation>();canvas->observePresentation(observed);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->fitToView();
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        QTRY_VERIFY_WITH_TIMEOUT(client.frameRevision()>=client.revision(),30000);
        if(!software){QTRY_VERIFY_WITH_TIMEOUT(client.compositionPacket() && canvas->compositionStatistics()["adoptions"].toULongLong()>0 && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision(),30000);
            QTRY_VERIFY_WITH_TIMEOUT(canvas->compositionStatistics()["preciseTransform"].toInt()>0,30000);}
        QElapsedTimer elapsed;elapsed.start();QVERIFY(client.beginTransform());
        QTRY_VERIFY_WITH_TIMEOUT(client.transformPoints().size()==16 && !client.transformBusy(),30000);
        const auto controlsMs=elapsed.elapsed();const auto initial=client.transformPoints();
        if(!software)QTRY_VERIFY_WITH_TIMEOUT(client.residentPreview() && client.residentPreview()->meshPreview,30000);
        if(!software && selected)QTRY_VERIFY_WITH_TIMEOUT(client.residentPreview()->prepared,30000);
        auto first=initial;for(auto &p:first)p=p.toPointF()+QPointF(39,24);
        QVERIFY(client.updateTransform(first,warp,0));
        const auto assetsMs=elapsed.elapsed();const auto source=client.residentPreview();
        const auto uploads=canvas->compositionStatistics()["uploads"].toULongLong();
        QVariantList points;
        for(int i=0;i<24;++i){points=initial;for(auto &p:points)p=p.toPointF()+QPointF(40+i,24);
            if(warp)points[5]=points[5].toPointF()+QPointF(12,-8);
            QVERIFY(client.updateTransform(points,warp,0));
            if(source){const auto frame=client.residentPreview();QVERIFY(frame);QCOMPARE(frame->sourceId,source->sourceId);
                QVERIFY(QLineF(QPointF(frame->vertices.front()[0],frame->vertices.front()[1]),points[0].toPointF()).length()<.01);
                for(int k=0;k<3;++k)QCOMPARE(frame->images[k].cacheKey(),source->images[k].cacheKey());}
            QTest::qWait(2);
        }
        if(source){const auto expected=points[0].toPointF();QTRY_VERIFY_WITH_TIMEOUT(observed->snapshot().identity.resident && QLineF(observed->snapshot().identity.firstVertex,expected).length()<.01,30000);
            QVERIFY(source->fullResolution);QTRY_VERIFY(source->uploads->load()==1);}
        if(!software){
            QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());const auto picture=window.grabWindow();QVERIFY(!picture.isNull());
            const auto pixel=[&](QPointF p){const auto screen=canvas->documentRect().topLeft()+p*canvas->zoom();return picture.pixelColor(qRound(screen.x()*window.devicePixelRatio()),qRound(screen.y()*window.devicePixelRatio()));};
            picture.save(QString("build/large-transform-%1.png").arg(QTest::currentDataTag()));
            if(content){
                // CanvasItem is the moving-source provider; CanvasPane.qml combines
                // its texture with the separately supplied stationary backdrop.
                QVERIFY(pixel({263,224}).blue()>200);QVERIFY(source);
                const auto backdrop=source->images[1].pixelColor(200,200);
                QVERIFY(backdrop.red()>245 && backdrop.alpha()==255);
            }
            else if(selected){QVERIFY(pixel({140,200}).red()<245);QVERIFY(pixel({250,230}).red()>245);}
            else {QVERIFY(pixel({30,2500}).red()<245);QVERIFY(pixel({200,2500}).red()>245);}
        }
        const auto nodeMs=elapsed.elapsed();const bool commit=!warp;
        QVERIFY(client.finishTransform(commit));QTRY_VERIFY_WITH_TIMEOUT(!client.transformActive() && !client.transformBusy() && !client.residentPreview(),60000);
        QTRY_COMPARE(client.undoDepth(),depth+(commit?1:0));QVERIFY2(client.lastError().isEmpty(),qPrintable(client.lastError()));
        if(commit){client.undo();QTRY_COMPARE_WITH_TIMEOUT(client.undoDepth(),depth,30000);QCOMPARE(client.selectionSteps(),selection);
            client.redo();QTRY_COMPARE_WITH_TIMEOUT(client.undoDepth(),depth+1,30000);}
        qInfo()<<"8888x5000 transform controls/assets/latest node/finish ms"<<controlsMs<<assetsMs<<nodeMs<<elapsed.elapsed()<<"software"<<software;
        canvas->setClient(nullptr);QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void selectedTransformFollowsLocalInput_data(){
        QTest::addColumn<bool>("warp");QTest::addColumn<int>("feather");QTest::addColumn<int>("fixtureWidth");
        for(bool warp:{false,true})for(int feather:{0,8})
            QTest::newRow(qPrintable(QString("%1-%2").arg(warp?"warp":"affine").arg(feather)))<<warp<<feather<<2048;
        QTest::newRow("wide-original-affine")<<false<<8<<9000;
        QTest::newRow("wide-original-warp")<<true<<8<<9000;
        QTest::newRow("small-affine")<<false<<8<<512;
        QTest::newRow("small-warp")<<true<<8<<512;
    }
    void selectedTransformFollowsLocalInput(){
        QFETCH(bool,warp);QFETCH(int,feather);QFETCH(int,fixtureWidth);const bool wide=fixtureWidth>4096;QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("selected-entry.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        const auto generation=client.generation();const auto path=fixtureWidth!=2048?QString():qEnvironmentVariable("DRAWVERSE_TRANSFORM_QUALITY_IMAGE");
        if(!path.isEmpty())QVERIFY(client.openDocument(QUrl::fromLocalFile(path)));
        else client.newDocument(fixtureWidth,wide?256:1152);
        QTRY_VERIFY_WITH_TIMEOUT(!client.fileBusy() && client.generation()!=generation && !client.layerEditBusy(),30000);
        const int width=client.documentWidth(),height=client.documentHeight();
        client.setSelectionFeather(feather);
        QVERIFY(client.editSelectionPath({{width*.1,height*.1},{width*.9,height*.15},{width*.85,height*.9},{width*.15,height*.85}},0,false));
        QTRY_VERIFY(!client.layerEditBusy() && client.selectionEnabled());
        const auto selection=client.selectionSteps();const auto depth=client.undoDepth();
        QQuickWindow window;window.resize(1000,600);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({1000,600});canvas->setClient(&client);
        auto observed=std::make_shared<CanvasPresentationObservation>();canvas->observePresentation(observed);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->fitToView();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("Requires GPU resident display");
        QTRY_VERIFY(canvas->compositionStatistics()["maxTextureEdge"].toInt()>0);
        if(wide)QTRY_VERIFY(client.frameRevision()>=client.revision());
        else QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision());
        QElapsedTimer elapsed;elapsed.start();QVERIFY(client.beginTransform());
        while(client.transformPoints().size()!=16 && elapsed.elapsed()<30000)QTest::qWait(1);
        QCOMPARE(client.transformPoints().size(),16);const auto controlsMs=elapsed.elapsed();const auto initial=client.transformPoints();
        QVariantList latest;int updates=0;
        do {
            latest=initial;for(auto &point:latest)point=point.toPointF()+QPointF(20+updates,10);
            if(warp)latest[5]=latest[5].toPointF()+QPointF(12,-8);
            QVERIFY(client.updateTransform(latest,warp,2));++updates;QTest::qWait(1);
        }while((!client.residentPreview() || elapsed.elapsed()<300) && elapsed.elapsed()<30000);
        QVERIFY(client.residentPreview());const auto assetsMs=elapsed.elapsed();
        QVERIFY(client.residentPreview()->meshPreview);QVERIFY(client.residentPreview()->fullResolution);
        QTRY_VERIFY(client.residentPreview()->prepared);
        const auto moving=client.residentPreview();const auto identity=moving->prepared;
        if(!wide){QCOMPARE(moving->images[0].size(),QSize(qRound(initial[3].toPointF().x()-initial[0].toPointF().x())+2,
            qRound(initial[12].toPointF().y()-initial[0].toPointF().y())+2));QCOMPARE(moving->images[1].size(),QSize(width,height));}
        else QVERIFY(moving->images[1].width()>4096);
        QVERIFY(client.selectionEnabled());QCOMPARE(client.selectionSteps(),selection);
        // Every accepted input must move the GUI mesh synchronously, without an actor round trip.
        for(int i=0;i<24;++i){
            latest=initial;for(auto &point:latest)point=point.toPointF()+QPointF(80+i,15);
            if(warp)latest[5]=latest[5].toPointF()+QPointF(12,-8);
            const auto sequence=client.residentPreview()->geometrySequence;
            QVERIFY(client.updateTransform(latest,warp,2));
            const auto frame=client.residentPreview();QVERIFY(frame->geometrySequence>sequence);QCOMPARE(frame->sourceId,moving->sourceId);
            QVERIFY(QLineF(QPointF(frame->vertices.front()[0],frame->vertices.front()[1]),latest[0].toPointF()).length()<.01);
            QCOMPARE(frame->images[0].cacheKey(),moving->images[0].cacheKey());
        }
        const auto expected=latest[0].toPointF();
        QTRY_VERIFY_WITH_TIMEOUT(observed->snapshot().identity.resident && QLineF(observed->snapshot().identity.firstVertex,expected).length()<.01,30000);
        const auto nodeMs=elapsed.elapsed();
        QVERIFY(client.updateTransform(initial,false,2));QCOMPARE(client.residentPreview()->sourceId,identity->sourceId);
        QVERIFY(client.updateTransform(latest,warp,2));QCOMPARE(client.residentPreview()->sourceId,moving->sourceId);
        QTRY_VERIFY(moving->uploads->load()>0 && identity->uploads->load()>0);
        // Early input may choose additional mip levels while sources prepare.
        // Warm both geometries, then require subsequent source switches to reuse them.
        for(int i=0;i<2;++i){QVERIFY(client.updateTransform(initial,false,2));QTest::qWait(80);QVERIFY(client.updateTransform(latest,warp,2));QTest::qWait(80);}
        const auto movingUploads=moving->uploads->load(),identityUploads=identity->uploads->load();
        QVERIFY(client.updateTransform(initial,false,2));QTest::qWait(80);
        QVERIFY(client.updateTransform(latest,warp,2));QTest::qWait(80);
        QCOMPARE(moving->uploads->load(),movingUploads);QCOMPARE(identity->uploads->load(),identityUploads);
        qInfo()<<"selected entry controls/assets/latest node ms"<<controlsMs<<assetsMs<<nodeMs<<"early inputs"<<updates;
        QVERIFY(client.finishTransform(false));QTRY_VERIFY_WITH_TIMEOUT(!client.transformActive() && !client.transformBusy() && !client.residentPreview(),30000);
        QCOMPARE(client.undoDepth(),depth);QCOMPARE(client.selectionSteps(),selection);QVERIFY(client.lastError().isEmpty());
        canvas->setClient(nullptr);QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void actualTransformImageKeepsOriginalTexels(){
        const auto path=qEnvironmentVariable("DRAWVERSE_TRANSFORM_QUALITY_IMAGE");
        if(path.isEmpty())QSKIP("Set DRAWVERSE_TRANSFORM_QUALITY_IMAGE to validate an actual source PNG");
        const QImage original(path);QVERIFY(!original.isNull());
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("quality.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        const auto generation=client.generation();QVERIFY(client.openDocument(QUrl::fromLocalFile(path)));
        QTRY_VERIFY_WITH_TIMEOUT(!client.fileBusy() && client.generation()!=generation,30000);
        QQuickWindow window;window.resize(1000,600);
        auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({1000,600});canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->fitToView();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)QSKIP("Actual mesh source uses D3D11");
        QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision());QVERIFY(client.beginTransform());
        QTRY_VERIFY_WITH_TIMEOUT(client.residentPreview() && client.residentPreview()->meshPreview,30000);
        const auto source=client.residentPreview();QVERIFY(source->fullResolution);
        const auto &image=source->images[0];
        // Raster bounds include the last partial 64px tile and transparent guard.
        QVERIFY(image.width()>=original.width()+2 && image.width()<original.width()+66);
        QVERIFY(image.height()>=original.height()+2 && image.height()<original.height()+66);
        int maximum=0;
        for(int y=0;y<original.height();++y)for(int x=0;x<original.width();++x){
            const auto a=image.pixelColor(x+1,y+1),b=original.pixelColor(x,y);
            maximum=std::max({maximum,std::abs(a.red()-b.red()),std::abs(a.green()-b.green()),std::abs(a.blue()-b.blue()),std::abs(a.alpha()-b.alpha())});
        }
        qInfo()<<"original source dimensions"<<original.size()<<"cached texture"<<image.size()<<"maximum RGBA8 channel error"<<maximum;
        QVERIFY(maximum<=1);
        auto points=client.transformPoints();for(auto &point:points)point=point.toPointF()+QPointF(3,2);
        QVERIFY(client.updateTransform(points,false,2));
        QTRY_VERIFY(source->uploads->load()==1);
        QCOMPARE(client.residentPreview()->images[0].cacheKey(),source->images[0].cacheKey());
        QVERIFY(client.finishTransform(false));QTRY_VERIFY_WITH_TIMEOUT(!client.transformActive() && !client.transformBusy(),30000);
        QTRY_VERIFY_WITH_TIMEOUT(!client.residentPreview(),30000);QCOMPARE(client.undoDepth(),0);QVERIFY(client.lastError().isEmpty());
        canvas->setClient(nullptr);QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void largeTransformUsesCachedScreenMesh_data(){
        QTest::addColumn<bool>("warp");QTest::addColumn<bool>("commit");QTest::addColumn<int>("width");QTest::addColumn<int>("height");
        QTest::newRow("affine-cancel")<<false<<false<<1536<<1024;QTest::newRow("warp-cancel")<<true<<false<<1536<<1024;
        QTest::newRow("affine-commit")<<false<<true<<1536<<1024;QTest::newRow("warp-commit")<<true<<true<<1536<<1024;
        QTest::newRow("wide-original-cancel")<<false<<false<<9000<<256;
    }
    void largeTransformUsesCachedScreenMesh(){
        QFETCH(bool,warp);QFETCH(bool,commit);QFETCH(int,width);QFETCH(int,height);QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("mesh.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());const auto generation=client.generation();client.newDocument(width,height);
        QTRY_VERIFY(client.generation()!=generation && !client.layerEditBusy());
        client.addLayer("large mesh");QTRY_VERIFY(client.layers().size()==2 && !client.layerEditBusy());
        client.setBrushColor(Qt::blue);client.activateBucket();QVERIFY(client.bucketFill({0,0}));QTRY_VERIFY(!client.layerEditBusy());client.activateBrush();
        const auto fixture=QUrl::fromLocalFile(temp.filePath("mesh.ora"));QVERIFY(client.saveDocument(fixture));QTRY_VERIFY_WITH_TIMEOUT(!client.fileBusy(),30000);
        const auto loadedGeneration=client.generation();QVERIFY(client.openDocument(fixture));QTRY_VERIFY_WITH_TIMEOUT(!client.fileBusy() && client.generation()!=loadedGeneration,30000);QCOMPARE(client.undoDepth(),0);
        const auto depth=client.undoDepth();QQuickWindow window;window.resize(600,400);
        auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({600,400});canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->fitToView();
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        if(!software){
            QTRY_VERIFY(canvas->compositionStatistics()["maxTextureEdge"].toInt()>0);
            if(width==1536)QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision());
        }
        QJsonObject policy{{"gpu",client.gpuCompositionEnabled()},{"residentGpu",client.residentGpuPreviewEnabled()},
            {"selection",client.selectionEnabled()},
            {"generation",double(client.generation())},{"revision",double(client.revision())},
            {"active",double(client.activeLayer())},{"targets",QJsonArray::fromVariantList(client.selectedLayers())},
            {"canvas",QJsonObject::fromVariantMap(canvas->compositionStatistics())},
            {"gpuBudget",double(CompositionBudget::gpuBytes.load())},{"reserved",double(CompositionBudget::gpuReservedBytes.load())}};
        if(const auto packet=client.compositionPacket()){
            policy["packetGeneration"]=double(packet->info.key.document_generation);policy["packetRevision"]=double(packet->info.key.revision);
            policy["operations"]=packet->operations.size();QJsonArray nodes;
            for(const auto &node:packet->nodes)nodes.append(QJsonObject{{"id",double(node.layer_id)},{"blend",int(node.reserved)},
                {"mask",int(node.mask_index)},{"tiles",int(node.tile_count)},{"whiteWidth",int(node.white_width)},{"whiteHeight",int(node.white_height)}});
            policy["nodes"]=nodes;
        }
        QVERIFY(client.beginTransform());QTRY_VERIFY_WITH_TIMEOUT(client.transformActive() && !client.transformBusy(),30000);
        policy["exact"]=bool(client.compositionPacket() && client.compositionPacket()->transform);
        policy["fallback"]=client.compositionFallback();save(QString("mesh-policy-")+QTest::currentDataTag(),policy);
        if(!software)QTRY_VERIFY_WITH_TIMEOUT(client.residentPreview() && client.residentPreview()->meshPreview,30000);
        auto points=client.transformPoints();QCOMPARE(points.size(),16);
        const auto source=client.residentPreview();const auto before=canvas->compositionStatistics();
        if(source){QVERIFY(source->fullResolution);
            QVERIFY(source->images[0].width()>=width+2 && source->images[0].width()<width+66);
            QVERIFY(source->images[0].height()>=height+2 && source->images[0].height()<height+66);}
        for(int step=0;step<12;++step){
            for(int i=0;i<16;++i)points[i]=points[i].toPointF()+QPointF(.75,.5);
            if(warp)points[5]=points[5].toPointF()+QPointF(1,-.5);
            QVERIFY(client.updateTransform(points,warp,2));
            if(source){
                const auto frame=client.residentPreview();QVERIFY(frame);QCOMPARE(frame->sourceId,source->sourceId);
                QVERIFY(frame->geometrySequence>source->geometrySequence);
                QCOMPARE(frame->vertices.front()[0],float(points[0].toPointF().x()));
                for(int i=0;i<3;++i)QCOMPARE(frame->images[i].cacheKey(),source->images[i].cacheKey());
                QVERIFY(!client.compositionPacket());
            }
        }
        QTRY_VERIFY(!client.transformBusy());QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());
        if(source){
            const auto picture=window.grabWindow();QVERIFY(!picture.isNull());
            const auto pixel=[&](QPointF p){const auto screen=canvas->documentRect().topLeft()+p*canvas->zoom();return picture.pixelColor(qRound(screen.x()*window.devicePixelRatio()),qRound(screen.y()*window.devicePixelRatio()));};
            QVERIFY(pixel({width*.45,height*.4}).blue()>220);if(width==1536)QVERIFY(pixel({4,height*.4}).red()>220);
        }
        if(source){QCOMPARE(canvas->compositionStatistics()["uploads"],before["uploads"]);QVERIFY(source->uploads->load()<=1);}
        QVERIFY(client.finishTransform(commit));QTRY_VERIFY_WITH_TIMEOUT(!client.transformActive() && !client.transformBusy(),30000);
        QTRY_VERIFY_WITH_TIMEOUT(!client.residentPreview(),30000);QTRY_COMPARE(client.undoDepth(),depth+(commit?1:0));
        if(commit){client.undo();QTRY_COMPARE(client.undoDepth(),depth);client.redo();QTRY_COMPARE(client.undoDepth(),depth+1);}
        QVERIFY(client.lastError().isEmpty());
        canvas->setClient(nullptr);QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void transformResourcesFollowViewAndTopology(){
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("reuse.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());const auto generation=client.generation();client.newDocument(1024,1024);
        QTRY_VERIFY(client.generation()!=generation && client.documentWidth()==1024 && client.documentHeight()==1024 && !client.layerEditBusy());
        client.addLayer("view-topology");QTRY_VERIFY(client.layers().size()==2 && !client.layerEditBusy());
        client.activateBrush();client.setBrushColor(Qt::red);client.setBrushRadius(24);
        const auto beforeStroke=client.undoDepth();QVERIFY(client.beginStroke({{512,512},1}));client.endStroke();QTRY_COMPARE(client.undoDepth(),beforeStroke+1);const auto depth=client.undoDepth();
        QQuickWindow window;window.resize(384,288);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,288});canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        if(!software)QTRY_VERIFY(canvas->compositionStatistics()["nodeRevision"].toULongLong()==client.revision());
        const bool precise=!software && canvas->compositionStatistics()["preciseTransform"].toInt()>0;
        QVERIFY(client.beginTransform());QTRY_VERIFY(client.transformActive() && !client.transformBusy());
        auto points=client.transformPoints();
        const auto update=[&](bool warp){
            for(int i=0;i<16;++i)points[i]=points[i].toPointF()+QPointF(2.25,1.5);
            const auto revision=client.revision();
            if(!client.updateTransform(points,warp,2))return false;
            return QTest::qWaitFor([&]{return client.revision()>revision && client.frameRevision()==client.revision() &&
                (!precise || (client.compositionPacket() && canvas->compositionStatistics()["nodeGeometry"].toULongLong()==client.compositionPacket()->geometrySequence));},5000);
        };
        QVERIFY(update(false));const auto first=canvas->compositionStatistics();
        window.resize(400,300);canvas->setSize({400,300});
        QTRY_VERIFY(client.frameRegion()==canvas->prefetchedDocumentRect() && client.frame().size()==requestedPixels(*canvas,window));
        if(precise){
            QTRY_VERIFY(client.compositionPacket() && client.compositionPacket()->region==canvas->prefetchedDocumentRect() && client.compositionPacket()->pixels==requestedPixels(*canvas,window));
            QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["nodeRequest"].toULongLong()==client.compositionPacket()->info.key.request_id && canvas->compositionStatistics()["nodeGeometry"].toULongLong()==client.compositionPacket()->geometrySequence);
            QVERIFY(canvas->compositionStatistics()["axisCreates"].toULongLong()>first["axisCreates"].toULongLong());
        }
        QVERIFY(update(false));const auto resized=canvas->compositionStatistics();
        points[5]=points[5].toPointF()+QPointF(7,-4);QVERIFY(update(true));
        if(precise)QVERIFY(canvas->compositionStatistics()["pageTableCreates"].toULongLong()>resized["pageTableCreates"].toULongLong());
        QVERIFY(update(true));QVERIFY(update(false));QVERIFY(update(false));
        if(precise){
            QSignalSpy swapped(&window,&QQuickWindow::frameSwapped);window.update();QTRY_VERIFY(!swapped.isEmpty());const auto gpu=window.grabWindow();
            qputenv("DRAWVERSE_GPU_COMPOSITION","0");emit client.frameChanged();swapped.clear();window.update();QTRY_VERIFY(!swapped.isEmpty());
            QVERIFY(difference(gpu,window.grabWindow())<=1);qputenv("DRAWVERSE_GPU_COMPOSITION","1");emit client.frameChanged();
        }
        QVERIFY(client.finishTransform(false));QTRY_VERIFY(!client.transformActive() && !client.transformBusy());
        QTRY_COMPARE(client.compositionHandoffRevision(),quint64(0));QCOMPARE(client.undoDepth(),depth);QVERIFY(client.lastError().isEmpty());
        auto report=QJsonObject::fromVariantMap(canvas->compositionStatistics());report["passed"]=true;save("transform-view-topology",report);
        canvas->setClient(nullptr);QSignalSpy stopped(&client,&PaintCoreClient::stopped);client.shutdown();QTRY_COMPARE(stopped.size(),1);
    }
    void transformCloseBeforeTarget_data(){QTest::addColumn<bool>("commit");QTest::newRow("commit")<<true;QTest::newRow("cancel")<<false;}
    void transformCloseBeforeTarget(){
        QFETCH(bool,commit);qputenv("DRAWVERSE_GPU_COMPOSITION","1");QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY(client.ready() && client.brushLibraryReady());client.newDocument(128,96);QTRY_VERIFY(!client.layerEditBusy());
        QQuickWindow window;window.resize(384,288);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,288});canvas->setClient(&client);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();
        QTRY_VERIFY(client.frameRevision()==client.revision() && client.frame().size()==requestedPixels(*canvas,window));
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        if(!software){QTRY_VERIFY(client.compositionPacket() && canvas->compositionStatistics()["nodeEpoch"].toULongLong()==client.compositionPacket()->info.key.device_epoch);emit client.frameChanged();}
        const auto original=client.frame();const auto depth=client.undoDepth();
        QVERIFY(client.beginTransform());QVERIFY(client.finishTransform(commit));
        QTRY_VERIFY(!client.transformActive() && !client.transformBusy());QTRY_VERIFY_WITH_TIMEOUT(client.compositionHandoffRevision()==0,15000);
        QTRY_COMPARE(client.frameRevision(),client.revision());QCOMPARE(client.frame(),original);QCOMPARE(client.undoDepth(),depth);QVERIFY(client.lastError().isEmpty());
    }
    void documentClientEpochRejectsOldHandoff(){
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");QTemporaryDir temp;PaintCoreClient a(nullptr,temp.filePath("prefs.ini"));
        QTRY_VERIFY2(a.ready() && a.brushLibraryReady(),qPrintable(a.lastError()));
        PaintCoreClient b(nullptr,temp.filePath("prefs.ini"),a.brushCatalogConnection());
        for(auto *client:{&a,&b}){QTRY_VERIFY2(client->ready() && client->brushLibraryReady(),qPrintable(client->lastError()));client->newDocument(128,96);QTRY_VERIFY(client->documentWidth()==128 && client->documentHeight()==96 && !client->layerEditBusy());}
        QCOMPARE(a.generation(),b.generation());QQuickWindow window;window.resize(384,288);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,288});
        canvas->setClient(&a);window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));canvas->actualSize();
        if(window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software)return;
        QTRY_VERIFY(a.compositionPacket() && canvas->compositionStatistics()["nodeEpoch"].toULongLong()==a.compositionPacket()->info.key.device_epoch);
        const auto old=a.compositionPacket()->info.key;canvas->setClient(&b);
        QTRY_VERIFY(b.compositionPacket() && canvas->compositionStatistics()["nodeEpoch"].toULongLong()==b.compositionPacket()->info.key.device_epoch);
        QVERIFY(old.device_epoch!=b.compositionPacket()->info.key.device_epoch);
        b.setMoveTool(true);QVERIFY(b.beginLayerMove({32,32},false));b.updateLayerMove({8,4});QTRY_VERIFY(!b.moveObservation()["starting"].toBool());
        canvas->setVisible(false);b.finishLayerMove({8,4},true);QTRY_VERIFY(!b.layerMoveActive() && b.compositionHandoffRevision()>0);
        const auto final=b.compositionHandoffRevision();b.compositionPrimaryAdopted(old.document_generation,old.device_epoch,final+100);
        QCOMPARE(b.compositionHandoffRevision(),final);canvas->setVisible(true);
        QTRY_VERIFY_WITH_TIMEOUT(b.compositionHandoffRevision()==0,15000);QVERIFY(b.lastError().isEmpty());
    }
    void windowResourceRelease(){
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");qunsetenv("DRAWVERSE_COMPOSITION_FAIL");
        QTRY_COMPARE(CompositionNode::reservedPayloadBytes(),0);
        for(int i=0;i<3;++i){
            {
                QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));
                QTRY_VERIFY(client.ready() && client.brushLibraryReady());client.newDocument(128,128);
                QTRY_VERIFY(client.documentWidth()==128 && !client.layerEditBusy());
                QQuickWindow window;window.resize(256,256);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({256,256});canvas->setClient(&client);
                window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));
                if(window.rendererInterface()->graphicsApi()!=QSGRendererInterface::Software){
                    QTRY_VERIFY_WITH_TIMEOUT(canvas->compositionStatistics()["adoptions"].toULongLong()>0,15000);
                    QVERIFY(CompositionNode::reservedPayloadBytes()>0);
                    QVERIFY(CompositionNode::reservedPayloadBytes()<=2ull*1024*1024*1024);
                }
            }
            QTRY_COMPARE(CompositionNode::reservedPayloadBytes(),0);
        }
    }
    void explicitFallback(){
        QFETCH(QString,failure);qputenv("DRAWVERSE_GPU_COMPOSITION","0");qunsetenv("DRAWVERSE_COMPOSITION_FAIL");
        QTemporaryDir temp;PaintCoreClient client(nullptr,temp.filePath("prefs.ini"));QTRY_VERIFY(client.ready() && client.brushLibraryReady());
        const int side=failure=="extent"?4096:failure.endsWith("budget")?2048:128;client.newDocument(side,side);QTRY_VERIFY(client.ready() && client.documentWidth()==side && !client.layerEditBusy());
        if(failure=="placed-image"){
            const auto raster=client.activeLayer();QImage image(16,16,QImage::Format_RGBA8888);image.fill(Qt::magenta);const auto path=temp.filePath("placed.png");QVERIFY(image.save(path));
            const auto revision=client.revision();QVERIFY(client.placeImage(QUrl::fromLocalFile(path)));QTRY_VERIFY(!client.fileBusy() && client.revision()>revision && !client.layerEditBusy());
            client.selectLayer(raster);QTRY_COMPARE(client.activeLayer(),raster);
        }
        if(failure=="group-budget"){
            const auto raster=client.activeLayer();const auto revision=client.revision();QVERIFY(client.groupLayer(raster,"CPU closure"));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
            client.selectLayer(raster);QTRY_COMPARE(client.activeLayer(),raster);
        }
        if(failure=="clipping-budget"){
            client.addLayer("clipped");QTRY_VERIFY(client.layers().size()==2 && !client.layerEditBusy());
            const auto revision=client.revision();QVERIFY(client.setLayerClipping(client.activeLayer(),true));QTRY_VERIFY(client.revision()>revision && !client.layerEditBusy());
            QTRY_VERIFY(client.layers().first().toMap()["clipped"].toBool());
        }
        if(failure=="operation-budget"){
            const auto generation=client.generation();QVERIFY(client.openDocument(QUrl::fromLocalFile(qEnvironmentVariable("DRAWVERSE_G4_FIXTURES")+"/budgets/operations.ora")));
            QTRY_VERIFY(!client.fileBusy() && client.generation()!=generation && !client.layerEditBusy());
            for(const auto &entry:client.layers()){const auto row=entry.toMap();if(!row["group"].toBool() && row["name"].toString()!="empty clip"){client.selectLayer(row["id"].toULongLong());break;}}
            QTRY_VERIFY(!client.layerEditBusy());
        }
        QQuickWindow window;window.resize(384,384);auto *canvas=new CanvasItem(window.contentItem());canvas->setSize({384,384});canvas->setClient(&client);canvas->setAcceptedMouseButtons(Qt::NoButton);
        window.show();QVERIFY(QTest::qWaitForWindowExposed(&window));
        QTRY_VERIFY(!client.frame().isNull() && client.frameRevision()==client.revision() && client.frameRegion()==canvas->prefetchedDocumentRect() && client.frame().size()==requestedPixels(*canvas,window));
        const auto revision=client.revision();const auto undo=client.undoDepth();const auto reference=client.frame();
        const bool software=window.rendererInterface()->graphicsApi()==QSGRendererInterface::Software;
        if(failure=="init" || failure=="upload")qputenv("DRAWVERSE_COMPOSITION_FAIL",failure.toUtf8());
        qputenv("DRAWVERSE_GPU_COMPOSITION","1");emit client.frameChanged();
        if(!software){
            if(failure=="init" || failure=="upload")QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["failures"].toInt(),1,15000);
            else if(failure.endsWith("budget") && failure!="operation-budget"){
                QTRY_COMPARE_WITH_TIMEOUT(canvas->compositionStatistics()["failures"].toInt(),1,15000);
                QVERIFY(canvas->compositionStatistics()["fallback"].toString().contains("budget"));
            }else QTRY_VERIFY_WITH_TIMEOUT(!client.compositionFallback().isEmpty() && client.compositionFallback().contains(failure=="extent"?"extent":"transport"),15000);
        }
        QTest::qWait(80);QCOMPARE(canvas->compositionStatistics()["adoptions"].toULongLong(),0);
        save("fallback-state-"+failure,{{"revision_before",double(revision)},{"revision_after",double(client.revision())},{"undo_before",undo},{"undo_after",client.undoDepth()},{"active",window.isActive()},{"drawing",client.drawing()},{"error",client.lastError()}});
        QCOMPARE(client.revision(),revision);QCOMPARE(client.undoDepth(),undo);QCOMPARE(client.frame(),reference);
        client.setBrushRadius(4);client.setBrushColor(Qt::black);
        InputSample input;input.position=failure=="placed-image"?QPointF(8,8):QPointF(double(client.documentWidth())/2,double(client.documentHeight())/2);
        QVERIFY(client.beginStroke(input));client.strokeTo(input);client.endStroke();
        QTRY_COMPARE(client.undoDepth(),undo+1);
        QTRY_VERIFY(client.frameRevision()==client.revision() && client.frame()!=reference);
        client.undo();QTRY_COMPARE(client.undoDepth(),undo);
        QTRY_VERIFY(client.frameRevision()==client.revision());QCOMPARE(client.frame(),reference);
        auto report=QJsonObject::fromVariantMap(canvas->compositionStatistics());report["passed"]=true;report["injected"]=failure;save("fallback-"+failure,report);
        qunsetenv("DRAWVERSE_COMPOSITION_FAIL");
    }
};
QTEST_MAIN(GpuCompositionTests)
#include "gpu_composition_tests.moc"
