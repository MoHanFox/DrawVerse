#include <QImage>
#include <QElapsedTimer>
#include <QPainter>
#include <windows.h>
#include <d3d11.h>
#include <wrl/client.h>
#include <cstdio>

using Microsoft::WRL::ComPtr;

static bool readFrame(void *data, DWORD size) {
    auto bytes = static_cast<char *>(data);
    while (size) {
        DWORD n = 0;
        if (!ReadFile(GetStdHandle(STD_INPUT_HANDLE), bytes, size, &n, nullptr) || !n) return false;
        bytes += n;
        size -= n;
    }
    return true;
}

int WINAPI WinMain(HINSTANCE instance, HINSTANCE, LPSTR args, int) {
    int w = 0, h = 0;
    if (std::sscanf(args, "%d %d", &w, &h) != 2 || w < 1 || h < 1 || w > 16384 || h > 16384) return 1;
    // Game Capture enumerates visible top-level windows. Keep the swap chain off desktop.
    wchar_t title[1024] = {};
    GetEnvironmentVariableW(L"DRAWVERSE_TITLE",title,1024);
    HWND window = CreateWindowExW(WS_EX_NOACTIVATE, L"STATIC", title, WS_POPUP,
        -30000, -30000, 320, 180, nullptr, nullptr, instance, nullptr);
    if (!window) return 2;
    ShowWindow(window, SW_SHOWNOACTIVATE);
    DXGI_SWAP_CHAIN_DESC desc{};
    desc.BufferDesc.Width = w;
    desc.BufferDesc.Height = h;
    desc.BufferDesc.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
    desc.SampleDesc.Count = 1;
    desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    desc.BufferCount = 2;
    desc.OutputWindow = window;
    desc.Windowed = TRUE;
    ComPtr<IDXGISwapChain> swap;
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> ctx;
    if (FAILED(D3D11CreateDeviceAndSwapChain(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, 0,
        nullptr, 0, D3D11_SDK_VERSION, &desc, &swap, &device, nullptr, &ctx))) return 3;
    ComPtr<ID3D11Texture2D> back, texture;
    if (FAILED(swap->GetBuffer(0, IID_PPV_ARGS(back.GetAddressOf())))) return 4;
    D3D11_TEXTURE2D_DESC td{};
    back->GetDesc(&td);
    td.BindFlags = td.MiscFlags = 0;
    if (FAILED(device->CreateTexture2D(&td, nullptr, &texture))) return 5;
    QImage output(w, h, QImage::Format_ARGB32_Premultiplied);
    if (output.isNull()) return 6;
    const QImage tile = QImage(QStringLiteral(":/qml/assets/transparency.png")).scaled(24,24);
    const QBrush grid(tile);
    QImage src;
    bool ready = false;
    QElapsedTimer presentClock;
    int fps = 60;
    while (IsWindow(window)) {
        MSG msg{};
        while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) DispatchMessageW(&msg);
        DWORD available = 0;
        if (!PeekNamedPipe(GetStdHandle(STD_INPUT_HANDLE), nullptr, 0, nullptr, &available, nullptr)) break;
        if (available) {
            qint32 header[8];
            if (!readFrame(header, sizeof header)) break;
            fps = qBound(1,int(header[7]),1000);
            if (header[0] || header[1]) {
                if (header[0]<1 || header[1]<1 || header[0]>8192 || header[1]>8192) return 7;
                src = QImage(header[0], header[1], QImage::Format_RGBA8888_Premultiplied);
                if (src.isNull() || !readFrame(src.bits(), DWORD(src.sizeInBytes()))) break;
            }
            QRect view = QRect(header[2],header[3],header[4],header[5]).intersected(src.rect());
            QPainter painter(&output);
            if (view.isEmpty() && !header[6]) painter.fillRect(output.rect(),QColor(24,25,27));
            else painter.fillRect(output.rect(),grid);
            painter.setRenderHint(QPainter::SmoothPixmapTransform);
            if (header[6]) {
                painter.drawImage(output.rect(), src);
                if (!view.isEmpty()) {
                    const int line = qMax(2, qMin(w,h)/400);
                    painter.setPen(QPen(QColor(245,65,65), line));
                    QRectF box(view.x()*double(w)/src.width(),view.y()*double(h)/src.height(),
                               view.width()*double(w)/src.width(),view.height()*double(h)/src.height());
                    painter.drawRect(box.adjusted(line*.5,line*.5,-line*.5,-line*.5));
                }
            } else if (!view.isEmpty()) {
                // Extend the camera into the unseen document before resorting to padding.
                const qreal factor = qMax(qreal(view.width())/w,qreal(view.height())/h);
                const qreal sw = qMin(qreal(src.width()),w*factor);
                const qreal sh = qMin(qreal(src.height()),h*factor);
                const QPointF center = QRectF(view).center();
                const QRectF camera(qBound(0.,center.x()-sw/2,src.width()-sw),
                                    qBound(0.,center.y()-sh/2,src.height()-sh),sw,sh);
                painter.drawImage(QRectF(output.rect()),src,camera);
            }
            painter.end();
            ctx->UpdateSubresource(texture.Get(),0,nullptr,output.bits(),UINT(output.bytesPerLine()),0);
            ready = true;
            // Accept the next frame while the current texture awaits presentation.
            DWORD sent;
            if (!WriteFile(GetStdHandle(STD_OUTPUT_HANDLE),"!",1,&sent,nullptr)) break;
        }
        const auto period = 1000000000LL/fps;
        if (ready && (!presentClock.isValid() || presentClock.nsecsElapsed()>=period)) {
            presentClock.start();
            ctx->CopyResource(back.Get(),texture.Get());
            if (FAILED(swap->Present(0,0))) return 8;
        }
        if (!available) MsgWaitForMultipleObjects(0,nullptr,FALSE,2,QS_ALLINPUT);
    }
    return 0;
}
