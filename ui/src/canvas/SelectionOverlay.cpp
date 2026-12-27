#include "canvas/SelectionOverlay.h"
#include <QPainter>
#include <QQuickWindow>
#include <cmath>

namespace {
// Dash pattern in device pixels. The white line is stroked in screen space so the pattern stays a
// constant size at any zoom; a document-space pattern stretches with zoom into a near-solid line.
// A short dash against a longer gap keeps the ants clearly dotted instead of reading as a line.
constexpr int kDashOn = 4;
constexpr int kDashGap = 4;
constexpr int kDashPeriod = kDashOn + kDashGap;
constexpr int kPhaseStep = 1;
// One step every 60ms: a calm crawl rather than a busy strobing outline.
constexpr int kTickMs = 80;

// Trace directed exposed pixel edges. Right turns keep diagonally touching islands separate;
// OddEvenFill preserves holes. Work is linear in mask area + perimeter, without path booleans
// over thousands of interior row rectangles. One visited byte per mask pixel bounds scratch.
QPainterPath maskBoundary(const QVariantList &pages,int w,int h,QPointF origin) {
    QPainterPath path;path.setFillRule(Qt::OddEvenFill);
    if(w<=0 || h<=0)return path;
    QVector<QByteArray> masks,marks;
    QVector<const uchar*> rows;
    QVector<char*> visited;
    for(const auto &page:pages) {
        masks.append(page.toByteArray());
        const auto &mask=masks.last();
        if(mask.size()%w || mask.size()/w>h-rows.size())return path;
        marks.append(QByteArray(mask.size(),'\0'));
        auto *flags=marks.last().data();
        for(qsizetype offset=0;offset<mask.size();offset+=w) {
            rows.append(reinterpret_cast<const uchar*>(mask.constData()+offset));
            visited.append(flags+offset);
        }
    }
    if(rows.size()!=h)return path;
    const auto inside=[&](int x,int y){return x>=0 && x<w && y>=0 && y<h && rows[y][x]>=128;};
    const auto edge=[&](int x,int y,int d){
        constexpr int dx[]{0,1,0,-1},dy[]{-1,0,1,0};
        return inside(x,y) && !inside(x+dx[d],y+dy[d]);
    };
    constexpr int cx[]{0,-1,-1,0},cy[]{0,0,-1,-1}; // cell whose directed edge starts at vertex
    constexpr int vx[]{1,1,0,0},vy[]{0,1,1,0};    // end vertex relative to that cell
    for(int y=0;y<h;++y)for(int x=0;x<w;++x){
        if(!edge(x,y,0) || (visited[y][x]&1))continue;
        int px=x,py=y,d=0;path.moveTo(origin+QPointF(x,y));
        do {
            visited[py][px]=char(visited[py][px]|(1<<d));
            const int ex=px+vx[d],ey=py+vy[d];
            int nd=d;
            for(const int candidate:{(d+1)%4,d,(d+3)%4})
                if(edge(ex+cx[candidate],ey+cy[candidate],candidate)){nd=candidate;break;}
            if(nd!=d)path.lineTo(origin+QPointF(ex,ey));
            px=ex+cx[nd];py=ey+cy[nd];d=nd;
        }while(px!=x || py!=y || d!=0);
        path.closeSubpath();
    }
    return path;
}
}

SelectionOverlay::SelectionOverlay(QQuickItem *parent):QQuickPaintedItem(parent){
    setAcceptedMouseButtons(Qt::NoButton);setAntialiasing(true);setClip(true);
    m_ants.setInterval(kTickMs);m_ants.setTimerType(Qt::CoarseTimer);
    connect(&m_ants,&QTimer::timeout,this,[this]{
        m_phase=(m_phase+kPhaseStep)%kDashPeriod;
        emit dashPhaseChanged();
        if(!m_maskOnly)update();
    });
}
void SelectionOverlay::componentComplete(){
    QQuickPaintedItem::componentComplete();
    syncAnimation();
}
void SelectionOverlay::setMaskOnly(bool maskOnly){if(maskOnly==m_maskOnly)return;m_maskOnly=maskOnly;rebuild();}
void SelectionOverlay::setSteps(const QVariantList &steps){if(steps==m_steps)return;m_steps=steps;m_shapes.clear();rebuild();}
void SelectionOverlay::setEnabledSelection(bool enabled){if(m_enabled==enabled)return;m_enabled=enabled;syncAnimation();update();emit geometryChanged();}
void SelectionOverlay::setDocumentRect(QRectF rect){if(rect==m_documentRect)return;const bool sizeChanged=rect.size()!=m_documentRect.size();m_documentRect=rect;if(sizeChanged && m_documentSize.isEmpty())rebuild();else{update();emit geometryChanged();}}
void SelectionOverlay::setDocumentSize(QSizeF size){if(size==m_documentSize || !std::isfinite(size.width()) || !std::isfinite(size.height()) || size.isEmpty())return;m_documentSize=size;rebuild();}
void SelectionOverlay::setPreview(QRectF rect){if(rect==m_preview)return;m_preview=rect;syncAnimation();update();emit geometryChanged();}
void SelectionOverlay::setPreviewPoints(const QVariantList &points){if(points==m_previewPoints)return;m_previewPoints=points;syncAnimation();update();emit geometryChanged();}
void SelectionOverlay::setPreviewKind(int kind){if(kind==m_previewKind)return;m_previewKind=kind;update();emit geometryChanged();}
void SelectionOverlay::setZoom(qreal zoom){if(!std::isfinite(zoom)||zoom<=0||zoom==m_zoom)return;m_zoom=zoom;if(m_documentSize.isEmpty())rebuild();else{update();emit geometryChanged();}}
void SelectionOverlay::syncAnimation(){
    // Marching ants only run while the owning window is actually on screen, so a hidden window,
    // a minimized window or a torn-down test scene never repaints forever.
    const bool hasOutline=m_enabled||!m_preview.isEmpty()||!m_previewPoints.isEmpty();
    QQuickWindow *host=window();
    const bool shown=host && host->isVisible() && host->visibility()!=QWindow::Minimized;
    const bool active=hasOutline&&shown&&isVisible();
    if(active && !m_ants.isActive())m_ants.start();
    else if(!active && m_ants.isActive())m_ants.stop();
}
void SelectionOverlay::itemChange(ItemChange change,const ItemChangeData &value){
    QQuickPaintedItem::itemChange(change,value);
    if(change==ItemVisibleHasChanged){syncAnimation();return;}
    if(change!=ItemSceneChange)return;
    syncAnimation();
    // Track the hosting window so hiding, minimizing or closing it stops the animation instead of
    // repainting a window nobody can see.
    if(m_hostWindow)m_hostWindow->disconnect(this);
    m_hostWindow=window();
    if(m_hostWindow){
        connect(m_hostWindow,&QWindow::visibleChanged,this,[this]{syncAnimation();});
        connect(m_hostWindow,&QWindow::visibilityChanged,this,[this]{syncAnimation();});
    }
}
void SelectionOverlay::rebuild(){
    QPainterPath full;full.addRect(QRectF(QPointF(),m_documentSize.isEmpty()?m_documentRect.size()/m_zoom:m_documentSize));
    m_path={};
    // Disjoint coverage pages are already a mask. Avoid tracing hundreds of
    // thousands of edges only to rasterize those edges back into a texture.
    m_directAlpha=m_maskOnly && !m_steps.isEmpty() && (m_documentSize.width()>4096 || m_documentSize.height()>4096);
    for(qsizetype i=0;m_directAlpha && i<m_steps.size();++i) {
        const auto step=m_steps.at(i).toMap();
        const int w=step.value("width").toInt(),h=step.value("height").toInt();
        m_directAlpha=step.value("shape").toInt()==3 && step.value("operation").toInt()==(i?1:0)
            && w>0 && h>0 && qint64(w)*h==step.value("mask").toByteArray().size();
    }
    if(m_directAlpha){syncAnimation();update();emit pathChanged();emit geometryChanged();return;}
    // Adjacent alpha pages form one contour. Never boolean-union thousands
    // of individual edges at each page seam, especially during view changes.
    qsizetype cached=0;
    for(qsizetype index=0;index<m_steps.size();++index){
        const auto &entry=m_steps[index];
        const auto step=entry.toMap();const int operation=step.value("operation").toInt();
        QPainterPath shape;
        QVariantList pages;
        int pageHeight=0;
        if(step.value("shape").toInt()==3) {
            pages.append(step.value("mask"));
            pageHeight=qRound(step.value("height").toDouble());
            const int continuation=operation==0 ? 1 : operation;
            while((continuation==1 || continuation==2) && index+1<m_steps.size()) {
                const auto next=m_steps[index+1].toMap();
                if(next.value("operation").toInt()!=continuation || next.value("shape").toInt()!=3 ||
                   next.value("x")!=step.value("x") || next.value("width")!=step.value("width") ||
                   next.value("y").toDouble()!=step.value("y").toDouble()+pageHeight)break;
                ++index;
                pageHeight+=qRound(next.value("height").toDouble());
                pages.append(next.value("mask"));
            }
        }
        if(cached<m_shapes.size())shape=m_shapes[cached];
        else {
        const QRectF rect(step.value("x").toDouble(),step.value("y").toDouble(),step.value("width").toDouble(),step.value("height").toDouble());
        if(step.value("shape").toInt()==2) {
            const auto points=step.value("points").toList();
            for(qsizetype i=0;i<points.size();++i){const auto p=points[i].toPointF();if(i==0)shape.moveTo(p);else shape.lineTo(p);}
            shape.closeSubpath();shape.setFillRule(Qt::OddEvenFill);
        } else if(step.value("shape").toInt()==3) {
            shape=maskBoundary(pages,qRound(rect.width()),pageHeight,rect.topLeft());
        } else if(step.value("shape").toInt()==1)shape.addEllipse(rect);else shape.addRect(rect);
        m_shapes.append(shape);
        }
        ++cached;
        switch(operation){case 0:m_path=shape;break;case 1:m_path=m_path.united(shape);break;case 2:m_path=m_path.subtracted(shape);break;case 3:m_path=m_path.intersected(shape);break;case 4:m_path=full.subtracted(m_path);break;default:break;}
    }
    if(!full.boundingRect().contains(m_path.boundingRect()))m_path=m_path.intersected(full);
    syncAnimation();update();emit pathChanged();emit geometryChanged();
}
void SelectionOverlay::paint(QPainter *painter){
    if(!m_enabled && m_preview.isEmpty() && m_previewPoints.isEmpty())return;
    painter->setRenderHint(QPainter::Antialiasing);
    if(m_maskOnly){
        m_maskRasterizations.fetch_add(1,std::memory_order_relaxed);
        painter->save();
        if(!m_documentSize.isEmpty())painter->scale(width()/m_documentSize.width(),height()/m_documentSize.height());
        if(m_directAlpha) {
            static const auto palette=[]{
                QList<QRgb> colors(256,qRgba(0,0,0,0));
                for(int i=128;i<256;++i)colors[i]=qRgb(255,255,255);
                return colors;
            }();
            for(const auto &value:m_steps) {
                const auto step=value.toMap();
                const auto mask=step.value("mask").toByteArray();
                const int w=step.value("width").toInt(),h=step.value("height").toInt();
                QImage band(reinterpret_cast<const uchar*>(mask.constData()),w,h,w,QImage::Format_Indexed8);
                band.setColorTable(palette);
                painter->drawImage(QPointF(step.value("x").toDouble(),step.value("y").toDouble()),band);
            }
        } else painter->fillPath(m_path,Qt::white);
        painter->restore();
        return;
    }
    painter->setBrush(Qt::NoBrush);
    // Solid black underlay in document space: it hugs the selection exactly.
    painter->save();
    painter->translate(m_documentRect.topLeft());painter->scale(m_zoom,m_zoom);
    QPen black(Qt::black,2);black.setCosmetic(true);
    painter->setPen(black);
    if(m_enabled)painter->drawPath(m_path);
    if(!m_preview.isEmpty() || !m_previewPoints.isEmpty())painter->drawPath(currentPreview());
    painter->restore();
    // Dashed white ants in screen space, so the dash length and the marching speed do not depend
    // on the document zoom.
    QTransform toScreen;toScreen.translate(m_documentRect.left(),m_documentRect.top());toScreen.scale(m_zoom,m_zoom);
    QPen white(Qt::white,1);white.setCosmetic(true);
    white.setDashPattern({qreal(kDashOn),qreal(kDashGap)});
    white.setDashOffset(m_phase);
    painter->setPen(white);
    if(m_enabled)painter->drawPath(toScreen.map(m_path));
    if(!m_preview.isEmpty() || !m_previewPoints.isEmpty())painter->drawPath(toScreen.map(currentPreview()));
}
QPainterPath SelectionOverlay::previewPath(const QRectF &rect,int kind){
    QPainterPath path;
    if(kind==1)path.addEllipse(rect);else path.addRect(rect);
    return path;
}

QPainterPath SelectionOverlay::currentPreview() const {
    if(m_previewKind<2)return previewPath(m_preview,m_previewKind);
    QPainterPath path;for(qsizetype i=0;i<m_previewPoints.size();++i){const auto p=m_previewPoints[i].toPointF();if(i==0)path.moveTo(p);else path.lineTo(p);}
    // The rubber band is open until commit; the closing edge is also shown for freehand paths.
    if(m_previewKind==2 && m_previewPoints.size()>2)path.closeSubpath();
    return path;
}
