// ARZ-Excalibur v1.0.1 — Clean-Room Adobe Premiere ExtendScript Host Layer
// 100% readable source, zero license checks, zero external telemetry.
// Cross-platform compatible with both macOS and Windows Adobe Premiere.

if (typeof $ === "undefined") {
    $ = {};
}

$.arzExcalibur = (function () {
    var qeEnabled = false;
    var NO_CLIPS_ERROR = "No clips found in the active sequence — drop a clip onto the timeline first.";

    function ensureQE() {
        if (!qeEnabled) {
            try {
                app.enableQE();
                qeEnabled = true;
            } catch (_e) {}
        }
        return (typeof qe !== "undefined") ? qe : null;
    }

    function getActiveSequence() {
        if (typeof app === "undefined" || !app.project) return null;
        return app.project.activeSequence || null;
    }

    function applyMath(currentVal, op, val) {
        if (op === "set") return val;
        if (op === "add") return currentVal + val;
        if (op === "sub") return currentVal - val;
        if (op === "mul") return currentVal * val;
        if (op === "div") return val !== 0 ? currentVal / val : currentVal;
        if (op === "percent") return currentVal * (val / 100.0);
        return val;
    }

    function getSelectedClips(seq) {
        if (!seq) return [];
        try {
            var sel = seq.getSelection();
            return sel || [];
        } catch (_e) {
            return [];
        }
    }

    function findFallbackClip(seq, isVideo) {
        if (!seq) return null;
        var playheadTicks = 0;
        try {
            var pos = seq.getPlayerPosition();
            if (pos && pos.ticks !== undefined) {
                playheadTicks = Number(pos.ticks);
            }
        } catch (_e) {}

        var groups = [];
        if (isVideo === true) {
            if (seq.videoTracks) groups.push({ tracks: seq.videoTracks, isVideo: true });
        } else if (isVideo === false) {
            if (seq.audioTracks) groups.push({ tracks: seq.audioTracks, isVideo: false });
        } else {
            if (seq.videoTracks) groups.push({ tracks: seq.videoTracks, isVideo: true });
            if (seq.audioTracks) groups.push({ tracks: seq.audioTracks, isVideo: false });
        }

        var g, tracks, t, trk, c, clip, startT, endT;

        // Pass 1: Clip intersecting current playhead on the topmost non-empty track
        for (g = 0; g < groups.length; g++) {
            tracks = groups[g].tracks;
            if (!tracks || !tracks.numTracks) continue;
            for (t = tracks.numTracks - 1; t >= 0; t--) {
                trk = tracks[t];
                if (!trk || !trk.clips || !trk.clips.numItems) continue;
                for (c = 0; c < trk.clips.numItems; c++) {
                    clip = trk.clips[c];
                    if (!clip || !clip.start || !clip.end) continue;
                    startT = Number(clip.start.ticks);
                    endT = Number(clip.end.ticks);
                    if (playheadTicks >= startT && playheadTicks <= endT) {
                        return { clip: clip, trackIndex: t, isVideo: groups[g].isVideo };
                    }
                }
            }
        }

        // Pass 2: If none intersects playhead, pick the nearest/first clip on track 0 (or lowest non-empty track)
        for (g = 0; g < groups.length; g++) {
            tracks = groups[g].tracks;
            if (!tracks || !tracks.numTracks) continue;
            for (t = 0; t < tracks.numTracks; t++) {
                trk = tracks[t];
                if (!trk || !trk.clips || !trk.clips.numItems) continue;
                var bestClip = null;
                var bestDist = Infinity;
                for (c = 0; c < trk.clips.numItems; c++) {
                    clip = trk.clips[c];
                    if (!clip || !clip.start || !clip.end) continue;
                    startT = Number(clip.start.ticks);
                    endT = Number(clip.end.ticks);
                    var dist = Math.min(Math.abs(playheadTicks - startT), Math.abs(playheadTicks - endT));
                    if (bestClip === null || dist < bestDist) {
                        bestClip = clip;
                        bestDist = dist;
                    }
                }
                if (bestClip !== null) {
                    return { clip: bestClip, trackIndex: t, isVideo: groups[g].isVideo };
                }
            }
        }

        return null;
    }

    function getTargetClips(seq, isVideo) {
        if (!seq) return [];
        var sel = getSelectedClips(seq);
        if (sel && sel.length > 0) {
            return sel;
        }
        var hit = findFallbackClip(seq, isVideo);
        if (hit && hit.clip) {
            try {
                if (typeof hit.clip.setSelected === "function") {
                    hit.clip.setSelected(true, true);
                }
            } catch (_e) {}
            return [hit.clip];
        }
        return [];
    }

    function setClipProperty(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var isVideoHint = (cmd.component === "Volume" || cmd.component === "Channel Volume") ? false : true;
        var clips = getTargetClips(seq, isVideoHint);
        if (!clips.length) {
            clips = getTargetClips(seq, null);
        }
        if (!clips.length) return { ok: false, error: NO_CLIPS_ERROR };

        var playhead = seq.getPlayerPosition();
        var updated = 0;

        for (var i = 0; i < clips.length; i++) {
            var clip = clips[i];
            if (!clip || !clip.components) continue;
            for (var c = 0; c < clip.components.numItems; c++) {
                var comp = clip.components[c];
                if (comp.displayName === cmd.component || comp.matchName === cmd.component) {
                    for (var p = 0; p < comp.properties.numItems; p++) {
                        var prop = comp.properties[p];
                        if (prop.displayName === cmd.param) {
                            if (cmd.op === "toggle_keyframe") {
                                if (!prop.isTimeVarying()) {
                                    prop.setTimeVarying(true);
                                }
                                prop.addKey(playhead);
                                updated++;
                            } else {
                                var cur = prop.getValue();
                                if (cur instanceof Array && typeof cmd.axis === "number") {
                                    var frameDim = cmd.axis === 0 ? Number(seq.frameSizeHorizontal) : Number(seq.frameSizeVertical);
                                    if (frameDim > 0 && (cmd.param === "Position" || cmd.param === "Anchor Point")) {
                                        var curPx = Number(cur[cmd.axis]) * frameDim;
                                        var nextPx = applyMath(curPx, cmd.op, Number(cmd.value));
                                        cur[cmd.axis] = nextPx / frameDim;
                                    } else {
                                        cur[cmd.axis] = applyMath(Number(cur[cmd.axis]), cmd.op, Number(cmd.value));
                                    }
                                    prop.setValue(cur, true);
                                } else {
                                    var nextVal = applyMath(Number(cur), cmd.op, Number(cmd.value));
                                    prop.setValue(nextVal, true);
                                }
                                updated++;
                            }
                        }
                    }
                }
            }
        }
        if (updated === 0) {
            return { ok: false, error: "Property '" + cmd.param + "' not found on target clip(s)." };
        }
        return { ok: true, updated: updated };
    }

    function matchQEClipOnTrack(qTrack, dClip) {
        if (!qTrack || !dClip || !dClip.start) return null;
        var targetTicks = String(dClip.start.ticks);
        var targetNum = Number(dClip.start.ticks);
        for (var qk = 0; qk < qTrack.numItems; qk++) {
            var qItem = qTrack.getItemAt(qk);
            if (!qItem || !qItem.start) continue;
            if (qItem.type && qItem.type === "Empty") continue;
            if (String(qItem.start.ticks) === targetTicks || Number(qItem.start.ticks) === targetNum) {
                return qItem;
            }
        }
        return null;
    }

    function forEachSelectedQEClip(isVideo, fn) {
        var domSeq = getActiveSequence();
        if (!domSeq) return { count: 0, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var q = ensureQE();
        if (!q || !q.project) return { count: 0, error: "Premiere QE interface unavailable." };
        var qeSeq = q.project.getActiveSequence();
        if (!qeSeq) return { count: 0, error: "No active sequence. Open a sequence in Adobe Premiere first." };

        var domTracks = isVideo ? domSeq.videoTracks : domSeq.audioTracks;
        var count = 0;
        var t, dTrack, qTrack, k, dClip, qMatch;

        for (t = 0; t < domTracks.numTracks; t++) {
            dTrack = domTracks[t];
            qTrack = isVideo ? qeSeq.getVideoTrackAt(t) : qeSeq.getAudioTrackAt(t);
            if (!qTrack || !dTrack || !dTrack.clips) continue;
            for (k = 0; k < dTrack.clips.numItems; k++) {
                dClip = dTrack.clips[k];
                if (dClip && dClip.isSelected()) {
                    qMatch = matchQEClipOnTrack(qTrack, dClip);
                    if (qMatch) {
                        fn(qMatch, dClip);
                        count++;
                    }
                }
            }
        }

        // Smart auto-target fallback when 0 clips of this media type are selected
        if (count === 0) {
            var fallback = findFallbackClip(domSeq, isVideo);
            if (fallback && fallback.clip) {
                try {
                    if (typeof fallback.clip.setSelected === "function") {
                        fallback.clip.setSelected(true, true);
                    }
                } catch (_e) {}
                qTrack = isVideo ? qeSeq.getVideoTrackAt(fallback.trackIndex) : qeSeq.getAudioTrackAt(fallback.trackIndex);
                qMatch = matchQEClipOnTrack(qTrack, fallback.clip);
                if (qMatch) {
                    fn(qMatch, fallback.clip);
                    count++;
                }
            }
        }

        if (count === 0) {
            return { count: 0, error: NO_CLIPS_ERROR };
        }
        return { count: count, error: null };
    }

    function applyEffect(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var q = ensureQE();
        if (!q || !q.project) return { ok: false, error: "Premiere QE interface unavailable." };
        var isVideo = cmd.is_video !== false;
        var effectObj = isVideo
            ? q.project.getVideoEffectByName(cmd.name)
            : q.project.getAudioEffectByName(cmd.name);
        if (!effectObj) return { ok: false, error: "Effect not found: " + cmd.name };

        var res = forEachSelectedQEClip(isVideo, function (qClip) {
            if (isVideo) {
                qClip.addVideoEffect(effectObj);
            } else {
                qClip.addAudioEffect(effectObj);
            }
        });
        if (res.error) return { ok: false, error: res.error };
        return { ok: true, applied: res.count };
    }

    function applyTransition(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var q = ensureQE();
        if (!q || !q.project) return { ok: false, error: "Premiere QE interface unavailable." };
        var isVideo = cmd.is_video !== false;
        var transObj = isVideo
            ? q.project.getVideoTransitionByName(cmd.name)
            : q.project.getAudioTransitionByName(cmd.name);
        if (!transObj) return { ok: false, error: "Transition not found: " + cmd.name };

        var res = forEachSelectedQEClip(isVideo, function (qClip) {
            if (isVideo) {
                qClip.addVideoTransition(transObj);
            } else {
                qClip.addAudioTransition(transObj);
            }
        });
        if (res.error) return { ok: false, error: res.error };
        return { ok: true, applied: res.count };
    }

    function qeListToArray(list) {
        var out = [];
        if (!list) return out;
        try {
            if (typeof list.length === "number") {
                for (var i = 0; i < list.length; i++) {
                    if (list[i]) out.push(String(list[i]));
                }
            } else if (typeof list.numItems === "number") {
                for (var j = 0; j < list.numItems; j++) {
                    var item = list[j] !== undefined ? list[j] : (list.getItemAt ? list.getItemAt(j) : null);
                    if (item) out.push(String(item.name || item));
                }
            }
        } catch (_e) {}
        return out;
    }

    function getHostInventory() {
        var q = ensureQE();
        var prefPath = "";
        var appPath = "";
        try { prefPath = String(app.getAppPrefPath || ""); } catch (_e1) {}
        try { appPath = String(app.path || ""); } catch (_e2) {}

        var vFx = [];
        var aFx = [];
        var vTr = [];
        var aTr = [];
        try { if (q && q.project && q.project.getVideoEffectList) vFx = qeListToArray(q.project.getVideoEffectList()); } catch (_e3) {}
        try { if (q && q.project && q.project.getAudioEffectList) aFx = qeListToArray(q.project.getAudioEffectList()); } catch (_e4) {}
        try { if (q && q.project && q.project.getVideoTransitionList) vTr = qeListToArray(q.project.getVideoTransitionList()); } catch (_e5) {}
        try { if (q && q.project && q.project.getAudioTransitionList) aTr = qeListToArray(q.project.getAudioTransitionList()); } catch (_e6) {}

        return {
            ok: true,
            pref_path: prefPath,
            app_path: appPath,
            video_effects: vFx,
            audio_effects: aFx,
            video_transitions: vTr,
            audio_transitions: aTr
        };
    }

    function applyCompiledPreset(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var preset = cmd.preset;
        if (!preset || !preset.effects) return { ok: false, error: "Invalid preset" };
        var q = ensureQE();
        if (!q || !q.project) return { ok: false, error: "Premiere QE interface unavailable." };

        var res = forEachSelectedQEClip(preset.is_video !== false, function (qClip, dClip) {
            for (var e = 0; e < preset.effects.length; e++) {
                var fx = preset.effects[e];
                var lookupName = fx.display_name || fx.match_name;
                if (fx.is_transition) {
                    var trObj = fx.is_video
                        ? (q.project.getVideoTransitionByName(lookupName) || (fx.match_name ? q.project.getVideoTransitionByName(fx.match_name) : null))
                        : (q.project.getAudioTransitionByName(lookupName) || (fx.match_name ? q.project.getAudioTransitionByName(fx.match_name) : null));
                    if (trObj) {
                        if (fx.is_video) qClip.addVideoTransition(trObj);
                        else qClip.addAudioTransition(trObj);
                    }
                    continue;
                }

                var fxObj = fx.is_video
                    ? (q.project.getVideoEffectByName(lookupName) || (fx.match_name ? q.project.getVideoEffectByName(fx.match_name) : null))
                    : (q.project.getAudioEffectByName(lookupName) || (fx.match_name ? q.project.getAudioEffectByName(fx.match_name) : null));
                if (fxObj) {
                    if (fx.is_video) qClip.addVideoEffect(fxObj);
                    else qClip.addAudioEffect(fxObj);
                } else {
                    var fallbackTr = fx.is_video
                        ? (q.project.getVideoTransitionByName(lookupName) || (fx.match_name ? q.project.getVideoTransitionByName(fx.match_name) : null))
                        : (q.project.getAudioTransitionByName(lookupName) || (fx.match_name ? q.project.getAudioTransitionByName(fx.match_name) : null));
                    if (fallbackTr) {
                        if (fx.is_video) qClip.addVideoTransition(fallbackTr);
                        else qClip.addAudioTransition(fallbackTr);
                        continue;
                    }
                }

                if (fx.params && fx.params.length) {
                    for (var c = dClip.components.numItems - 1; c >= 0; c--) {
                        var comp = dClip.components[c];
                        if (comp.matchName === fx.match_name || (fx.display_name && comp.displayName === fx.display_name)) {
                            for (var pi = 0; pi < fx.params.length; pi++) {
                                var pRecipe = fx.params[pi];
                                for (var dp = 0; dp < comp.properties.numItems; dp++) {
                                    if (comp.properties[dp].displayName === pRecipe.name) {
                                        try {
                                            comp.properties[dp].setValue(pRecipe.current_value, true);
                                        } catch (_e) {}
                                        break;
                                    }
                                }
                            }
                            break;
                        }
                    }
                }
            }
        });
        if (res.error) return { ok: false, error: res.error };
        return { ok: true, applied: res.count };
    }

    function trimToPlayhead(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var playhead = seq.getPlayerPosition();
        var clips = getTargetClips(seq, null);
        if (!clips.length) return { ok: false, error: NO_CLIPS_ERROR };
        var updated = 0;

        for (var i = 0; i < clips.length; i++) {
            var clip = clips[i];
            if (Number(playhead.ticks) > Number(clip.start.ticks) && Number(playhead.ticks) < Number(clip.end.ticks)) {
                if (cmd.trim_in) {
                    var deltaSeconds = playhead.seconds - clip.start.seconds;
                    var newIn = new Time();
                    newIn.seconds = clip.inPoint.seconds + deltaSeconds;
                    clip.inPoint = newIn;
                    clip.start = playhead;
                } else {
                    clip.end = playhead;
                }
                updated++;
            }
        }
        if (updated === 0) {
            return { ok: false, error: "Playhead must be positioned inside the target clip(s) to trim." };
        }
        return { ok: true, updated: updated };
    }

    function moveClipToPlayhead(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var playhead = seq.getPlayerPosition();
        var clips = getTargetClips(seq, null);
        if (!clips.length) return { ok: false, error: NO_CLIPS_ERROR };
        for (var i = 0; i < clips.length; i++) {
            var dur = clips[i].duration.seconds;
            if (cmd.align_start) {
                clips[i].move(playhead.seconds - clips[i].start.seconds);
            } else {
                clips[i].move((playhead.seconds - dur) - clips[i].start.seconds);
            }
        }
        return { ok: true, updated: clips.length };
    }

    function nestClips(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var clips = getTargetClips(seq, null);
        if (!clips.length) return { ok: false, error: NO_CLIPS_ERROR };
        var subSeq = seq.createSubsequence(true);
        if (subSeq && cmd.sequence_name) {
            subSeq.name = cmd.sequence_name;
        }
        return { ok: true, nested: clips.length };
    }

    function addMarker(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var playhead = seq.getPlayerPosition();
        if (cmd.on_clip) {
            var clips = getTargetClips(seq, null);
            if (!clips.length) return { ok: false, error: NO_CLIPS_ERROR };
            var added = 0;
            for (var i = 0; i < clips.length; i++) {
                if (clips[i].projectItem && clips[i].projectItem.getMarkers) {
                    var m = clips[i].projectItem.getMarkers().createMarker(clips[i].inPoint.seconds);
                    m.name = cmd.name || "ARZ Marker";
                    m.setColorByIndex(cmd.color_index || 0);
                    added++;
                }
            }
            return { ok: added > 0, added: added, error: added > 0 ? null : "Target clip does not support markers." };
        } else {
            var sm = seq.markers.createMarker(playhead.seconds);
            sm.name = cmd.name || "ARZ Marker";
            sm.setColorByIndex(cmd.color_index || 0);
        }
        return { ok: true };
    }

    function movePlayhead(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var cur = seq.getPlayerPosition();
        var frameTicks = Number(seq.timebase);
        var nextTicks = Math.max(0, Number(cur.ticks) + Number(cmd.delta_frames) * frameTicks);
        seq.setPlayerPosition(String(nextTicks));
        return { ok: true };
    }

    function selectClipsRelative(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var playheadTicks = Number(seq.getPlayerPosition().ticks);
        var groups = [seq.videoTracks, seq.audioTracks];
        var selected = 0;
        for (var g = 0; g < groups.length; g++) {
            for (var t = 0; t < groups[g].numTracks; t++) {
                var trk = groups[g][t];
                for (var c = 0; c < trk.clips.numItems; c++) {
                    var clip = trk.clips[c];
                    var hit = cmd.after
                        ? Number(clip.start.ticks) >= playheadTicks
                        : Number(clip.end.ticks) <= playheadTicks;
                    clip.setSelected(hit, true);
                    if (hit) selected++;
                }
            }
        }
        return { ok: true, selected: selected };
    }

    function setTracksState(cmd) {
        var seq = getActiveSequence();
        if (!seq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var tracks = cmd.track_kind === "audio" ? seq.audioTracks : seq.videoTracks;
        for (var t = 0; t < tracks.numTracks; t++) {
            if (cmd.field === "mute") {
                var nextMute = cmd.toggle ? (tracks[t].isMuted() ? 0 : 1) : 1;
                tracks[t].setMute(nextMute);
            }
        }
        return { ok: true, tracks: tracks.numTracks };
    }

    function capturePreviewFrame(cmd) {
        var domSeq = getActiveSequence();
        if (!domSeq) return { ok: false, error: "No active sequence. Open a sequence in Adobe Premiere first." };
        var q = ensureQE();
        if (!q || !q.project) return { ok: false, error: "Premiere QE interface unavailable." };
        var qeSeq = q.project.getActiveSequence();
        if (!qeSeq || !qeSeq.exportFramePNG) return { ok: false, error: "QE exportFramePNG unavailable" };
        var ticks = domSeq.getPlayerPosition().ticks;
        var ok = qeSeq.exportFramePNG(ticks, cmd.output_path);
        return { ok: Boolean(ok), path: cmd.output_path };
    }

    function dispatch(jsonStr) {
        try {
            var cmd = JSON.parse(jsonStr);
            var out;
            switch (cmd.action) {
                case "get_host_inventory": out = getHostInventory(); break;
                case "capture_preview_frame": out = capturePreviewFrame(cmd); break;
                case "set_clip_property": out = setClipProperty(cmd); break;
                case "apply_effect": out = applyEffect(cmd); break;
                case "apply_transition": out = applyTransition(cmd); break;
                case "apply_compiled_preset": out = applyCompiledPreset(cmd); break;
                case "trim_to_playhead": out = trimToPlayhead(cmd); break;
                case "move_clip_to_playhead": out = moveClipToPlayhead(cmd); break;
                case "nest_clips": out = nestClips(cmd); break;
                case "add_marker": out = addMarker(cmd); break;
                case "move_playhead": out = movePlayhead(cmd); break;
                case "select_clips_relative_to_playhead": out = selectClipsRelative(cmd); break;
                case "set_tracks_state": out = setTracksState(cmd); break;
                case "run_jsx_file": $.evalFile(cmd.path); out = { ok: true }; break;
                default: out = { ok: false, error: "Unknown action: " + cmd.action };
            }
            return JSON.stringify(out);
        } catch (err) {
            return JSON.stringify({ ok: false, error: String(err) });
        }
    }

    return { dispatch: dispatch };
})();
