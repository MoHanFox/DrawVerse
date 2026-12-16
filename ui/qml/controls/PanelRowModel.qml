import QtQuick

// Clients supply unique (kind, id) pairs and flat, immutable row snapshots.
// All mutations go through synchronize. Never retain get() proxies across edits.
ListModel {
    dynamicRoles: true
    property var snapshot: []

    function key(row) { return (row.kind || "layer") + ":" + row.id }
    function equalFields(a, b) {
        if (a === b) return true
        const names = Object.keys(a)
        if (names.length !== Object.keys(b).length) return false
        for (const name of names)
            if (a[name] !== b[name]) return false
        return true
    }

    function synchronize(rows) {
        const old = snapshot
        const wanted = new Set()
        for (const row of rows) wanted.add(key(row))

        // Filter first so narrowing a search never moves surviving delegates.
        const kept = []
        for (let i = 0; i < old.length;) {
            if (wanted.has(key(old[i]))) {
                kept.push(old[i++])
                continue
            }
            const start = i++
            while (i < old.length && !wanted.has(key(old[i]))) ++i
            remove(kept.length, i - start)
        }

        const existing = new Set()
        for (const row of kept) existing.add(key(row))
        let cursor = 0
        for (let i = 0; i < rows.length;) {
            const target = key(rows[i])
            if (!existing.has(target)) {
                const start = i
                const batch = []
                do { batch.push({entry: rows[i++]}) }
                while (i < rows.length && !existing.has(key(rows[i])))
                insert(start, batch)
                continue
            }
            // Only a real reorder needs a lookup. Move a whole matching run.
            if (key(kept[cursor]) !== target) {
                let from = cursor + 1
                while (key(kept[from]) !== target) ++from
                let n = 1
                while (from + n < kept.length && i + n < rows.length
                       && key(kept[from + n]) === key(rows[i + n])) ++n
                move(i + from - cursor, i, n)
                const block = kept.splice(from, n)
                kept.splice(cursor, 0, ...block)
            }
            if (!equalFields(kept[cursor], rows[i]))
                setProperty(i, "entry", rows[i])
            ++cursor
            ++i
        }
        snapshot = rows
    }
}
