import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const PENDING_DIRECTORY = '/var/lib/elrice';
const PENDING_FILE = `${PENDING_DIRECTORY}/notifications.json`;
const ICON_DIRECTORY = `${PENDING_DIRECTORY}/icons`;
const ICON_SIZE = 64;
const WRITE_DELAY_MS = 500;
const MAX_ENTRIES = 50;

export class PendingNotificationStore {
    constructor() {
        this._file = Gio.File.new_for_path(PENDING_FILE);
        this._iconTheme = new St.IconTheme();
        this._exportedIcons = new Map();
        GLib.mkdir_with_parents(ICON_DIRECTORY, 0o755);
        this._sourceSignals = new Map();
        this._writeTimeoutId = 0;
        this._cancellable = new Gio.Cancellable();
        this._tray = Main.messageTray;
        this._sourceAddedId = this._tray.connect('source-added', (tray, source) => this._watchSource(source));
        this._sourceRemovedId = this._tray.connect('source-removed', (tray, source) => this._unwatchSource(source));
        for (const source of this._tray.getSources())
            this._watchSource(source);
        this._scheduleWrite();
    }

    _watchSource(source) {
        if (this._sourceSignals.has(source))
            return;
        const ids = [
            source.connect('notification-added', () => this._scheduleWrite()),
            source.connect('notification-removed', () => this._scheduleWrite()),
        ];
        this._sourceSignals.set(source, ids);
        this._scheduleWrite();
    }

    _unwatchSource(source) {
        const ids = this._sourceSignals.get(source);
        if (!ids)
            return;
        for (const id of ids)
            source.disconnect(id);
        this._sourceSignals.delete(source);
        this._scheduleWrite();
    }

    _scheduleWrite() {
        if (this._writeTimeoutId)
            return;
        this._writeTimeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT_IDLE, WRITE_DELAY_MS, () => {
            this._writeTimeoutId = 0;
            this._write();
            return GLib.SOURCE_REMOVE;
        });
    }

    _collect() {
        const entries = [];
        for (const source of this._sourceSignals.keys()) {
            const application = source.title || 'Notification';
            for (const notification of source.notifications ?? []) {
                const time = notification.datetime?.to_unix() ?? Math.floor(Date.now() / 1000);
                const icon = this._exportIcon(notification.gicon) ?? this._exportIcon(source.icon);
                entries.push(icon ? {app: application, time, icon} : {app: application, time});
            }
        }
        entries.sort((first, second) => second.time - first.time);
        return entries.slice(0, MAX_ENTRIES);
    }

    _resolveIconPath(gicon) {
        if (gicon instanceof Gio.FileIcon)
            return gicon.get_file().get_path();
        try {
            return this._iconTheme.lookup_by_gicon(gicon, ICON_SIZE, 0)?.get_filename() ?? null;
        } catch (error) {
            return null;
        }
    }

    _exportIcon(gicon) {
        if (!gicon)
            return null;
        const key = gicon.to_string();
        if (!key)
            return null;
        if (this._exportedIcons.has(key))
            return this._exportedIcons.get(key);
        const path = this._resolveIconPath(gicon);
        if (!path) {
            this._exportedIcons.set(key, null);
            return null;
        }
        const extension = path.toLowerCase().endsWith('.svg') ? 'svg' : 'png';
        const name = `${GLib.compute_checksum_for_string(GLib.ChecksumType.SHA1, key, -1)}.${extension}`;
        this._exportedIcons.set(key, name);
        Gio.File.new_for_path(path).copy_async(
            Gio.File.new_for_path(`${ICON_DIRECTORY}/${name}`), Gio.FileCopyFlags.OVERWRITE,
            GLib.PRIORITY_DEFAULT_IDLE, this._cancellable, null,
            (file, result) => {
                try {
                    file.copy_finish(result);
                } catch (error) {
                    if (!error.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                        console.warn(`standby-glass: cannot export notification icon: ${error.message}`);
                }
            });
        return name;
    }

    _write() {
        const bytes = new TextEncoder().encode(JSON.stringify(this._collect()));
        this._file.replace_contents_bytes_async(
            new GLib.Bytes(bytes), null, false, Gio.FileCreateFlags.REPLACE_DESTINATION, this._cancellable,
            (file, result) => {
                try {
                    file.replace_contents_finish(result);
                } catch (error) {
                    if (!error.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                        console.warn(`standby-glass: cannot save pending notifications: ${error.message}`);
                }
            });
    }

    destroy() {
        if (this._writeTimeoutId) {
            GLib.source_remove(this._writeTimeoutId);
            this._writeTimeoutId = 0;
            this._write();
        }
        this._tray.disconnect(this._sourceAddedId);
        this._tray.disconnect(this._sourceRemovedId);
        for (const [source, ids] of this._sourceSignals) {
            for (const id of ids)
                source.disconnect(id);
        }
        this._sourceSignals.clear();
    }
}
