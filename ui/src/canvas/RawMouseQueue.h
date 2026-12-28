#pragma once
#ifdef Q_OS_WIN
#include <QtCore/qt_windows.h>
#include <QObject>
#include <QPoint>
#include <mutex>
#include <thread>
#include <functional>
#include <vector>
#include <future>
#include <utility>
#include <algorithm>

// One foreground-only registration per process. The receiver never touches Qt
// canvas state. Only the GUI thread claims and drains an active stroke.
class RawMouseQueue final : public QObject {
public:
    struct Batch {
        std::vector<QPoint> points;
        int reports=0;
        bool lost=false;

        // Bound work per segment and retain turns and reversals. Coordinates
        // are physical screen pixels, before canvas zoom and DPI conversion.
        void simplify() {
            if(points.size()<3)return;
            size_t write=1;
            for(size_t start=0;start+1<points.size();){
                const QPointF a=points[start];
                size_t end=std::min(start+24,points.size()-1);
                for(;end>start+1;--end){
                    const QPointF d=QPointF(points[end])-a;
                    const double length2=QPointF::dotProduct(d,d);
                    if(length2==0)continue;
                    size_t i=start+1;
                    for(;i<end;++i){
                        const QPointF p=QPointF(points[i])-a;
                        const double t=std::clamp(QPointF::dotProduct(p,d)/length2,0.,1.);
                        const auto error=p-t*d;
                        if(QPointF::dotProduct(error,error)>1.5625)break;
                    }
                    if(i==end)break;
                }
                points[write++]=points[end];
                start=end;
            }
            points.resize(write);
        }
    };
    static RawMouseQueue &instance(){static RawMouseQueue q;return q;}
    quint64 claim(quint32 time,std::function<void()> notify){
        std::lock_guard lock(mutex);
        if(!down || qAbs(qint64(qint32(time-pressTime)))>50)return 0;
        wake=std::move(notify);
        return serial;
    }
    Batch take(quint64 id,bool finish){
        std::lock_guard lock(mutex);
        if(id!=serial)return {{},0,true};
        if(finish)wake={};
        return std::exchange(batch,Batch{});
    }
private:
    std::mutex mutex;
    std::thread thread;
    HWND receiver=nullptr;
    Batch batch;
    quint64 serial=0;
    DWORD pressTime=0;
    bool down=false,scheduled=false;
    POINT last{};
    std::function<void()> wake;
    RawMouseQueue(){
        std::promise<HWND> started;
        auto ready=started.get_future();
        thread=std::thread([this,&started]{
            HWND hwnd=CreateWindowExW(0,L"STATIC",L"",0,0,0,0,0,HWND_MESSAGE,nullptr,nullptr,nullptr);
            RAWINPUTDEVICE device{1,2,0,hwnd};
            if(!hwnd || !RegisterRawInputDevices(&device,1,sizeof(device))){
                if(hwnd)DestroyWindow(hwnd);
                started.set_value(nullptr);return;
            }
            started.set_value(hwnd);
            MSG msg{};
            while(GetMessageW(&msg,nullptr,0,0)>0){
                if(msg.message==WM_APP+1)break;
                if(msg.message==WM_INPUT)receive(msg);
                DispatchMessageW(&msg);
            }
            RAWINPUTDEVICE remove{1,2,RIDEV_REMOVE,nullptr};
            RegisterRawInputDevices(&remove,1,sizeof(remove));
            DestroyWindow(hwnd);
        });
        receiver=ready.get();
    }
    ~RawMouseQueue() override {
        if(receiver)PostMessageW(receiver,WM_APP+1,0,0);
        thread.join();
    }
    void receive(const MSG &msg){
        RAWINPUT raw{};UINT size=sizeof(raw);
        if(GetRawInputData(reinterpret_cast<HRAWINPUT>(msg.lParam),RID_INPUT,&raw,&size,sizeof(RAWINPUTHEADER))==UINT(-1)
            || raw.header.dwType!=RIM_TYPEMOUSE)return;
        const auto &m=raw.data.mouse;
        std::lock_guard lock(mutex);
        if(m.usButtonFlags&RI_MOUSE_LEFT_BUTTON_DOWN){
            ++serial;down=true;pressTime=msg.time;batch={};last=msg.pt;wake={};
        }
        if(!down)return;
        if(m.usButtonFlags&RI_MOUSE_LEFT_BUTTON_UP){down=false;return;}
        if(!m.lLastX && !m.lLastY && !(m.usFlags&MOUSE_MOVE_ABSOLUTE))return;
        ++batch.reports;
        // MSG.pt follows Windows acceleration and multi-monitor scaling.
        if(msg.pt.x==last.x && msg.pt.y==last.y)return;
        last=msg.pt;
        if(batch.points.size()>=2048){batch.lost=true;return;}
        batch.points.emplace_back(last.x,last.y);
        if(!wake || scheduled)return;
        scheduled=true;
        QMetaObject::invokeMethod(this,[this]{
            std::function<void()> fn;
            {std::lock_guard lock(mutex);scheduled=false;fn=wake;}
            if(fn)fn();
        },Qt::QueuedConnection);
    }
};
#endif

