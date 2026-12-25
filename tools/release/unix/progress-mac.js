// macOS: the setup's progress window (osascript -l JavaScript, run by
// launcher.sh while revs-prepare works). Reads $REVS_PROGRESS_DIR/progress
// ("<percent>\t<text>", rewritten by the launcher) twice a second and closes
// when $REVS_PROGRESS_DIR/done appears (or when the launcher ends it).
// REVS_PROGRESS_TEST=<seconds>: never shows the window, prints what it would
// show and stops after that long (a check that the script runs).
ObjC.import('Cocoa');

function run() {
    const env = $.NSProcessInfo.processInfo.environment;
    const get = (k) => {
        const v = env.objectForKey(k);
        return v.isNil() ? '' : ObjC.unwrap(v);
    };
    const dir = get('REVS_PROGRESS_DIR');
    const title = get('REVS_TITLE') || 'Resident Evil: The Mercenaries VS.';
    const test = parseFloat(get('REVS_PROGRESS_TEST') || '0');
    const fm = $.NSFileManager.defaultManager;

    const app = $.NSApplication.sharedApplication;
    if (!test) {
        app.setActivationPolicy($.NSApplicationActivationPolicyRegular);
    }
    const w = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
        $.NSMakeRect(0, 0, 480, 150), $.NSWindowStyleMaskTitled, $.NSBackingStoreBuffered, false);
    w.title = title;
    const head = $.NSTextField.labelWithString('Setting up the game from your copy. This takes several minutes; the game starts by itself when it is done.');
    head.frame = $.NSMakeRect(20, 86, 440, 44);
    head.preferredMaxLayoutWidth = 440;
    head.lineBreakMode = $.NSLineBreakByWordWrapping;
    w.contentView.addSubview(head);
    const bar = $.NSProgressIndicator.alloc.initWithFrame($.NSMakeRect(20, 56, 440, 20));
    bar.indeterminate = false;
    bar.minValue = 0;
    bar.maxValue = 100;
    w.contentView.addSubview(bar);
    const line = $.NSTextField.labelWithString('Starting');
    line.frame = $.NSMakeRect(20, 20, 440, 22);
    w.contentView.addSubview(line);
    if (!test) {
        w.center;
        w.makeKeyAndOrderFront(null);
        app.activateIgnoringOtherApps(true);
    }

    let last = '';
    const start = Date.now();
    for (;;) {
        if (dir && fm.fileExistsAtPath(dir + '/done')) break;
        if (test && Date.now() - start > test * 1000) break;
        const s = $.NSString.stringWithContentsOfFileEncodingError(dir + '/progress', $.NSUTF8StringEncoding, null);
        if (!s.isNil()) {
            const t = ObjC.unwrap(s).trim();
            if (t && t !== last) {
                last = t;
                const tab = t.indexOf('\t');
                const pct = parseFloat(t.slice(0, tab)) || 0;
                bar.doubleValue = pct;
                line.stringValue = t.slice(tab + 1) + ' (' + Math.round(pct) + '%)';
                if (test) console.log(pct + ' ' + t.slice(tab + 1));
            }
        }
        // Let the window draw and take clicks for half a second.
        const until = $.NSDate.dateWithTimeIntervalSinceNow(0.5);
        for (;;) {
            const ev = app.nextEventMatchingMaskUntilDateInModeDequeue($.NSEventMaskAny, until, $.NSDefaultRunLoopMode, true);
            if (ev.isNil()) break;
            app.sendEvent(ev);
        }
    }
    w.close;
}
