#pragma once

#include <QByteArray>
#include <QtGlobal>
#include <QSettings>
#include <QDir>
#include <algorithm>

inline constexpr int defaultUiPercent=125;
inline int uiPercent(const QString &file) {
    const auto key=QStringLiteral("interface/scalePercent");
    const int value=file.isEmpty()
        ? QSettings(QSettings::NativeFormat,QSettings::UserScope,"DrawVerse","DrawVerse").value(key,defaultUiPercent).toInt()
        : QSettings(file,QSettings::IniFormat).value(key,defaultUiPercent).toInt();
    return value>=100 && value<=175 ? value : defaultUiPercent;
}
#include <cmath>

// Call once before QGuiApplication so every native window shares the same scale.
inline void configureUiScale(int percent=defaultUiPercent) {
    bool valid = false;
    const double external = qgetenv("QT_SCALE_FACTOR").toDouble(&valid);
    const double base = valid && std::isfinite(external) && external > 0 ? external : 1.;
    const double scaled = base * (percent/100.);
    qputenv("QT_SCALE_FACTOR", QByteArray::number(std::isfinite(scaled) ? scaled : 1., 'g', 17));
}
