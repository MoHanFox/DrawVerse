#include "Replay.h"
#include <QFutureWatcher>
#include <QCoreApplication>
#include <QtConcurrentRun>
#include <QTemporaryDir>
#include <QFileInfo>
#include <QPainter>
#include <QSaveFile>
#ifdef Q_OS_WIN
#include <mfapi.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <wrl/client.h>
#include <QScopeGuard>
using Microsoft::WRL::ComPtr;

namespace {
bool encode(const QStringList &paths,const QString &dest,int fps,int seconds,int hold,
            const std::function<void(int)> &report) {
    if(FAILED(CoInitializeEx(nullptr,COINIT_MULTITHREADED)))return false;
    auto co=qScopeGuard([]{CoUninitialize();});
    if(FAILED(MFStartup(MF_VERSION)))return false;
    auto mf=qScopeGuard([]{MFShutdown();});
    QTemporaryDir temp(QFileInfo(dest).absolutePath()+"/dv-video-XXXXXX");
    if(!temp.isValid())return false;
    const auto path=temp.filePath("output.mp4");
    QImage last(paths.last());
    if(last.isNull())return false;
    const int w=(last.width()+1)&~1,h=(last.height()+1)&~1;
    ComPtr<IMFAttributes> config;
    ComPtr<IMFSinkWriter> writer;
    if(FAILED(MFCreateAttributes(&config,1)))return false;
    config->SetUINT32(MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,TRUE);
    if(FAILED(MFCreateSinkWriterFromURL(reinterpret_cast<LPCWSTR>(path.utf16()),nullptr,config.Get(),&writer)))return false;
    auto type=[&](ComPtr<IMFMediaType> &t,GUID subtype) {
        return SUCCEEDED(MFCreateMediaType(&t)) &&
            SUCCEEDED(t->SetGUID(MF_MT_MAJOR_TYPE,MFMediaType_Video)) &&
            SUCCEEDED(t->SetGUID(MF_MT_SUBTYPE,subtype)) &&
            SUCCEEDED(t->SetUINT32(MF_MT_INTERLACE_MODE,MFVideoInterlace_Progressive)) &&
            SUCCEEDED(MFSetAttributeSize(t.Get(),MF_MT_FRAME_SIZE,w,h)) &&
            SUCCEEDED(MFSetAttributeRatio(t.Get(),MF_MT_FRAME_RATE,fps,1)) &&
            SUCCEEDED(MFSetAttributeRatio(t.Get(),MF_MT_PIXEL_ASPECT_RATIO,1,1));
    };
    ComPtr<IMFMediaType> output,input;
    DWORD stream=0;
    if(!type(output,MFVideoFormat_H264) || !type(input,MFVideoFormat_NV12))return false;
    output->SetUINT32(MF_MT_AVG_BITRATE,qBound(2000000,w*h*6,50000000));
    if(FAILED(writer->AddStream(output.Get(),&stream)) ||
       FAILED(writer->SetInputMediaType(stream,input.Get(),nullptr)) ||
       FAILED(writer->BeginWriting()))return false;
    const qint64 n=seconds?seconds*fps:paths.size(), total=n+hold*fps;
    int prev=-1;
    QByteArray yuv(w*h*3/2,Qt::Uninitialized);
    for(qint64 i=0;i<total;i++) {
        const int index=i>=n-1?paths.size()-1:i*(paths.size()-1)/(n-1);
        if(index!=prev) {
            QImage image=index==paths.size()-1?last:QImage(paths[index]);
            if(image.isNull())return false;
            QImage rgb(w,h,QImage::Format_RGB32);
            if(rgb.isNull())return false;
            rgb.fill(Qt::white);
            QPainter p(&rgb);
            p.setRenderHint(QPainter::SmoothPixmapTransform);
            QSize fit=image.size().scaled(w,h,Qt::KeepAspectRatio);
            p.drawImage(QRect((w-fit.width())/2,(h-fit.height())/2,fit.width(),fit.height()),image);
            p.end();
            // BT.601 limited range, average chroma over each 2x2 block.
            auto *bytes=reinterpret_cast<uchar*>(yuv.data());
            for(int y=0;y<h;y+=2)for(int x=0;x<w;x+=2) {
                int r=0,g=0,b=0;
                for(int j=0;j<2;j++) {
                    auto row=reinterpret_cast<const QRgb*>(rgb.constScanLine(y+j));
                    for(int k=0;k<2;k++) {
                        const QRgb c=row[x+k];
                        r+=qRed(c);g+=qGreen(c);b+=qBlue(c);
                        bytes[(y+j)*w+x+k]=16+((66*qRed(c)+129*qGreen(c)+25*qBlue(c)+128)>>8);
                    }
                }
                auto *uv=bytes+w*h+y/2*w+x;
                uv[0]=128+((-38*r-74*g+112*b+512)>>10);
                uv[1]=128+((112*r-94*g-18*b+512)>>10);
            }
            prev=index;
        }
        ComPtr<IMFMediaBuffer> buffer;
        ComPtr<IMFSample> sample;
        BYTE *data=nullptr;
        if(FAILED(MFCreateMemoryBuffer(DWORD(yuv.size()),&buffer)) ||
           FAILED(buffer->Lock(&data,nullptr,nullptr)))return false;
        memcpy(data,yuv.constData(),yuv.size());
        buffer->Unlock();
        const auto time=i*10000000/fps;
        if(FAILED(buffer->SetCurrentLength(DWORD(yuv.size()))) ||
           FAILED(MFCreateSample(&sample)) || FAILED(sample->AddBuffer(buffer.Get())) ||
           FAILED(sample->SetSampleTime(time)) ||
           FAILED(sample->SetSampleDuration((i+1)*10000000/fps-time)) ||
           FAILED(writer->WriteSample(stream,sample.Get())))return false;
        if(i%12==0)report(int(i*100/total));
    }
    if(FAILED(writer->Finalize()))return false;
    writer.Reset();
    QFile encoded(path);
    QSaveFile file(dest);
    if(!encoded.open(QIODevice::ReadOnly) || !file.open(QIODevice::WriteOnly))return false;
    while(!encoded.atEnd()){
        auto block=encoded.read(1024*1024);
        if(block.isEmpty() || file.write(block)!=block.size())return false;
    }
    return file.commit();
}
}
#endif

void Replay::exportVideo(QUrl url,int fps,int seconds,int hold) {
    if(exporting || loading || !url.isLocalFile() || !flushHistory() || files.isEmpty())return;
    QString path=url.toLocalFile();
    if(!path.endsWith(".mp4",Qt::CaseInsensitive))path+=".mp4";
#ifdef Q_OS_WIN
    QStringList paths;
    for(const auto &name:files)paths.append(folder+"/"+name);
    failure.clear();
    exporting=true;
    percent=0;
    emit changed();
    auto *watch=new QFutureWatcher<bool>(this);
    connect(watch,&QFutureWatcher<bool>::finished,this,[this,watch]{
        exporting=false;
        percent=watch->result()?100:-1;
        if(percent<0)failure=tr("MP4 export failed");
        watch->deleteLater();
        emit changed();
    });
    QPointer<Replay> guard(this);
    watch->setFuture(QtConcurrent::run([=] {
        return encode(paths,path,qBound(1,fps,60),qBound(0,seconds,3600),qBound(0,hold,30),
            [guard](int value){
                QMetaObject::invokeMethod(qApp,[guard,value]{
                    if(guard && guard->exporting){guard->percent=value;emit guard->changed();}
                },Qt::QueuedConnection);
            });
    }));
#else
    failure=tr("MP4 export requires Windows");
    emit changed();
#endif
}
