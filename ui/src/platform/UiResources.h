#pragma once
#include <QResource>
#include <QFontDatabase>
#include <QGuiApplication>
#include <qqml.h>
#include "ShortcutSettings.h"
#include "canvas/ReplayItem.h"


inline void initializeDrawVerseUiResources() {
#ifdef Q_OS_WIN
    // Set the family list before any Quick controls resolve their defaults.
    QFont uiFont = QGuiApplication::font();
    QStringList families;
    for (const auto &name : {QStringLiteral("Segoe UI Variable Text"), QStringLiteral("Segoe UI Variable"),
                             QStringLiteral("Segoe UI"), QStringLiteral("Noto Sans SC"),
                             QStringLiteral("Microsoft YaHei UI")}) {
        if (QFontDatabase::hasFamily(name))
            families.append(name);
    }
    families.append(uiFont.families());
    families.removeDuplicates();
    uiFont.setFamilies(families);
    QGuiApplication::setFont(uiFont);
#endif
    static const int replayType=qmlRegisterType<ReplayItem>("DrawVerse",1,0,"ReplaySurface");
    Q_UNUSED(replayType);
    static const int shortcutType=qmlRegisterSingletonType<ShortcutSettings>("DrawVerse",1,0,"ShortcutSettings",[](QQmlEngine *,QJSEngine *) -> QObject * {return new ShortcutSettings;});
    Q_UNUSED(shortcutType);
    Q_INIT_RESOURCE(ui_resources);
    // Direct qrc URLs do not import the packaging module. Keep its cache
    // registration alive when linking the UI as a static library.
    Q_INIT_RESOURCE(qmlcache_drawverse_ui);
}
