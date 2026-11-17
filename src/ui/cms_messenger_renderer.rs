// [LAYER: UI]
//! Facebook Messenger-style live chat widget rendered on published CMS Contact pages.

use crate::domain::cms::{ui_strings_for_locale, CmsUiStrings};
use crate::plumbing::escape_html;

/// Renders a zero-maintenance Facebook Messenger-inspired live chat widget in English.
#[allow(dead_code)]
pub fn render_contact_messenger_html(site_title: &str, slug: &str) -> String {
    render_contact_messenger_html_with_ui(site_title, slug, &ui_strings_for_locale("en"))
}

/// Renders the Messenger chat widget localized with native UI copy for the active locale.
pub fn render_contact_messenger_html_with_ui(
    site_title: &str,
    slug: &str,
    ui: &CmsUiStrings,
) -> String {
    let initials: String = site_title
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let initials = if initials.is_empty() {
        "H3".to_string()
    } else {
        initials
    };
    let safe_title = escape_html(site_title);
    let safe_slug = escape_html(slug);
    let safe_initials = escape_html(&initials);
    let initials_json = crate::plumbing::html::safe_script_json(&initials);
    let safe_sub = escape_html(ui.messenger_sub);
    let safe_welcome = escape_html(ui.messenger_welcome);
    let safe_placeholder = escape_html(ui.messenger_placeholder);
    let safe_send = escape_html(ui.messenger_send);

    format!(
        r##"<section class="msgr-shell" data-msgr-slug="{safe_slug}" aria-label="Live Messenger Chat with {safe_title}">
  <style>
    .msgr-shell {{ margin-top:24px; border:1px solid rgba(128,128,128,0.22); border-radius:18px; overflow:hidden; background:var(--cms-card, #ffffff); color:var(--cms-text, #0f172a); box-shadow:0 16px 40px rgba(0,0,0,0.08); max-width:680px; }}
    .msgr-head {{ display:flex; align-items:center; justify-content:space-between; gap:12px; padding:14px 18px; border-bottom:1px solid rgba(128,128,128,0.16); }}
    .msgr-peer {{ display:flex; align-items:center; gap:11px; min-width:0; }}
    .msgr-ava {{ position:relative; width:40px; height:40px; border-radius:9999px; background:#0084ff; color:#fff; display:flex; align-items:center; justify-content:center; font-size:14px; font-weight:700; flex-shrink:0; }}
    .msgr-dot {{ position:absolute; right:0; bottom:0; width:11px; height:11px; border-radius:9999px; background:#22c55e; border:2px solid var(--cms-card, #ffffff); }}
    .msgr-title {{ font-size:14px; font-weight:700; line-height:1.2; }}
    .msgr-sub {{ font-size:12px; opacity:0.7; margin-top:2px; }}
    .msgr-status {{ font-size:11px; font-weight:600; padding:4px 10px; border-radius:9999px; background:rgba(0,132,255,0.12); color:#0084ff; }}
    .msgr-topics {{ display:flex; align-items:center; flex-wrap:wrap; gap:6px; padding:9px 16px; border-bottom:1px solid rgba(128,128,128,0.12); font-size:11px; }}
    .msgr-topic {{ border:1px solid rgba(128,128,128,0.28); background:transparent; color:inherit; border-radius:9999px; padding:3px 10px; font-size:11px; font-weight:600; cursor:pointer; opacity:0.78; }}
    .msgr-topic.active {{ border-color:#0084ff; background:rgba(0,132,255,0.14); color:#0084ff; opacity:1; }}
    .msgr-log {{ height:330px; overflow-y:auto; padding:16px; display:flex; flex-direction:column; gap:10px; background:rgba(128,128,128,0.04); }}
    .msgr-row {{ display:flex; align-items:flex-end; gap:8px; max-width:82%; }}
    .msgr-row.visitor {{ align-self:flex-end; flex-direction:row-reverse; }}
    .msgr-row.owner {{ align-self:flex-start; }}
    .msgr-mini-ava {{ width:26px; height:26px; border-radius:9999px; background:#0084ff; color:#fff; font-size:10px; font-weight:700; display:flex; align-items:center; justify-content:center; flex-shrink:0; }}
    .msgr-bubble {{ padding:9px 14px; border-radius:18px; font-size:13.5px; line-height:1.45; word-break:break-word; white-space:pre-wrap; }}
    .msgr-row.owner .msgr-bubble {{ background:rgba(128,128,128,0.14); border-bottom-left-radius:5px; }}
    .msgr-row.visitor .msgr-bubble {{ background:#0084ff; color:#ffffff; border-bottom-right-radius:5px; }}
    .msgr-time {{ font-size:10px; opacity:0.55; margin-top:3px; padding:0 4px; }}
    .msgr-starters {{ display:flex; flex-wrap:wrap; gap:6px; padding:8px 16px 4px; }}
    .msgr-chip {{ border:1px solid rgba(0,132,255,0.35); background:rgba(0,132,255,0.08); color:#0084ff; border-radius:9999px; padding:5px 11px; font-size:12px; font-weight:600; cursor:pointer; }}
    .msgr-chip:hover {{ background:#0084ff; color:#fff; }}
    .msgr-form {{ display:flex; flex-wrap:wrap; align-items:flex-end; gap:8px; padding:12px 14px; border-top:1px solid rgba(128,128,128,0.16); }}
    .msgr-name {{ width:122px; border:1px solid rgba(128,128,128,0.28); border-radius:9999px; padding:7px 12px; font-size:12px; background:transparent; color:inherit; }}
    .msgr-input {{ flex:1; min-width:150px; border:1px solid rgba(128,128,128,0.28); border-radius:18px; padding:8px 14px; font-size:13px; line-height:1.35; background:transparent; color:inherit; resize:none; max-height:92px; font-family:inherit; }}
    .msgr-send {{ width:36px; height:36px; border-radius:9999px; border:none; background:#0084ff; color:#fff; font-size:15px; font-weight:700; cursor:pointer; display:inline-flex; align-items:center; justify-content:center; flex-shrink:0; }}
    .msgr-send.like {{ background:rgba(0,132,255,0.12); color:#0084ff; }}
    .msgr-send:disabled {{ opacity:0.45; cursor:default; }}
  </style>
  <header class="msgr-head">
    <div class="msgr-peer">
      <div class="msgr-ava" aria-hidden="true">{safe_initials}<span class="msgr-dot" id="msgr-ava-dot"></span></div>
      <div>
        <div class="msgr-title">{safe_title}</div>
        <div class="msgr-sub" id="msgr-sub-text">{safe_sub}</div>
      </div>
    </div>
    <div style="display:flex;align-items:center;gap:6px;">
      <button type="button" class="msgr-chip" id="msgr-sound-btn" aria-pressed="true" title="Toggle message sound alerts" style="font-size:11px;padding:3px 8px;">🔔</button>
      <button type="button" class="msgr-chip" id="msgr-export-btn" title="Download chat transcript" style="font-size:11px;padding:3px 9px;">Transcript</button>
      <span class="msgr-status" id="msgr-conn-status">Connected</span>
    </div>
  </header>
  <div class="msgr-topics" id="msgr-topics" aria-label="Conversation topic">
    <span style="opacity:0.6;font-weight:600;">Topic:</span>
    <button type="button" class="msgr-topic active" data-topic="General">General</button>
    <button type="button" class="msgr-topic" data-topic="Pricing">Pricing</button>
    <button type="button" class="msgr-topic" data-topic="Sales">Sales</button>
    <button type="button" class="msgr-topic" data-topic="Support">Support</button>
  </div>
  <div class="msgr-log" id="msgr-log" role="log" aria-live="polite">
    <div class="msgr-row owner">
      <div class="msgr-mini-ava" aria-hidden="true">{safe_initials}</div>
      <div>
        <div class="msgr-bubble">{safe_welcome}</div>
      </div>
    </div>
  </div>
  <div id="msgr-typing" style="display:none;padding:0 16px 6px;font-size:11.5px;opacity:0.7;">{safe_title} is typing…</div>
  <div id="msgr-seen" style="display:none;padding:0 18px 6px;font-size:10.5px;opacity:0.65;text-align:right;">Delivered</div>
  <div id="msgr-csat" style="display:none;flex-wrap:wrap;padding:8px 16px;border-top:1px solid rgba(128,128,128,0.14);align-items:center;justify-content:space-between;gap:8px;font-size:12px;">
    <span id="msgr-csat-label">Conversation resolved · Was this helpful?</span>
    <span style="display:flex;align-items:center;gap:6px;">
      <input type="text" id="msgr-csat-note" placeholder="Optional feedback..." maxlength="200" style="border:1px solid rgba(128,128,128,0.28);border-radius:9999px;padding:3px 9px;font-size:11px;background:transparent;color:inherit;width:130px;" />
      <button type="button" class="msgr-chip" data-csat="5">👍 Yes</button>
      <button type="button" class="msgr-chip" data-csat="1">👎 No</button>
    </span>
  </div>
  <div class="msgr-starters" id="msgr-starters">
    <button type="button" class="msgr-chip" data-starter="Hi! I have a question about pricing and plans.">Pricing &amp; plans</button>
    <button type="button" class="msgr-chip" data-starter="I would like to schedule a quick demo.">Book a demo</button>
    <button type="button" class="msgr-chip" data-starter="I need help with my account or setup.">Support</button>
  </div>
  <form class="msgr-form" id="msgr-form">
    <input type="text" class="msgr-name" id="msgr-name" placeholder="Your name" aria-label="Your name" maxlength="48" />
    <input type="email" class="msgr-name" id="msgr-email" placeholder="Email (optional)" aria-label="Email address" maxlength="120" style="width:142px;" />
    <textarea rows="1" class="msgr-input" id="msgr-input" placeholder="{safe_placeholder}" aria-label="{safe_placeholder}" maxlength="2000"></textarea>
    <button type="button" class="msgr-send like" id="msgr-like-btn" title="Send quick thumbs up" aria-label="Send thumbs up">👍</button>
    <button type="submit" class="msgr-send" id="msgr-send" aria-label="{safe_send}">➤</button>
  </form>
  <script>
    (function() {{
      var root = document.querySelector('.msgr-shell');
      if (!root) return;
      var slug = root.getAttribute('data-msgr-slug');
      var initials = {initials_json};
      var storageKey = 'galxai_msgr_' + slug;
      var trailKey = 'galxai_msgr_trail_' + slug;
      var origTitle = document.title;
      var unreadWhileHidden = 0;
      var soundEnabled = true;

      var logEl = document.getElementById('msgr-log');
      var formEl = document.getElementById('msgr-form');
      var nameEl = document.getElementById('msgr-name');
      var emailEl = document.getElementById('msgr-email');
      var inputEl = document.getElementById('msgr-input');
      var sendEl = document.getElementById('msgr-send');
      var likeEl = document.getElementById('msgr-like-btn');
      var statusEl = document.getElementById('msgr-conn-status');
      var startersEl = document.getElementById('msgr-starters');
      var typingEl = document.getElementById('msgr-typing');
      var seenEl = document.getElementById('msgr-seen');
      var soundBtn = document.getElementById('msgr-sound-btn');
      var transcript = [];
      var seenIds = new Set();
      var es = null;
      var state = {{ threadId: null, visitorToken: null, visitorName: '', visitorEmail: '', topic: 'General' }};
      try {{
        var saved = JSON.parse(localStorage.getItem(storageKey) || 'null');
        if (saved && saved.threadId && saved.visitorToken) state = Object.assign(state, saved);
      }} catch (e) {{}}
      if (state.visitorName) nameEl.value = state.visitorName;
      if (state.visitorEmail && emailEl) emailEl.value = state.visitorEmail;

      // Record visitor page trail for owner context (tawk.to / Zoho SalesIQ pattern).
      var trail = [];
      try {{
        trail = JSON.parse(sessionStorage.getItem(trailKey) || '[]');
        var curPath = window.location.pathname + window.location.search;
        if (curPath && trail.indexOf(curPath) === -1) {{
          trail.push(curPath);
          if (trail.length > 10) trail = trail.slice(-10);
          sessionStorage.setItem(trailKey, JSON.stringify(trail));
        }}
      }} catch (e) {{ trail = [window.location.pathname]; }}

      function highlightTopic(topic) {{
        root.querySelectorAll('[data-topic]').forEach(function(btn) {{
          btn.classList.toggle('active', btn.getAttribute('data-topic') === topic);
        }});
      }}
      highlightTopic(state.topic || 'General');
      root.querySelectorAll('[data-topic]').forEach(function(btn) {{
        btn.addEventListener('click', function() {{
          state.topic = btn.getAttribute('data-topic') || 'General';
          highlightTopic(state.topic);
          try {{ localStorage.setItem(storageKey, JSON.stringify(state)); }} catch (e) {{}}
        }});
      }});

      function playChime() {{
        if (!soundEnabled) return;
        try {{
          var Ctx = window.AudioContext || window.webkitAudioContext;
          if (!Ctx) return;
          var ctx = new Ctx();
          var osc = ctx.createOscillator();
          var gain = ctx.createGain();
          osc.type = 'sine';
          osc.frequency.setValueAtTime(660, ctx.currentTime);
          osc.frequency.exponentialRampToValueAtTime(880, ctx.currentTime + 0.08);
          gain.gain.setValueAtTime(0.06, ctx.currentTime);
          gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.14);
          osc.connect(gain); gain.connect(ctx.destination);
          osc.start(); osc.stop(ctx.currentTime + 0.15);
        }} catch (e) {{}}
      }}

      if (soundBtn) {{
        soundBtn.addEventListener('click', function() {{
          soundEnabled = !soundEnabled;
          soundBtn.textContent = soundEnabled ? '🔔' : '🔇';
          soundBtn.setAttribute('aria-pressed', soundEnabled ? 'true' : 'false');
        }});
      }}

      document.addEventListener('visibilitychange', function() {{
        if (!document.hidden && unreadWhileHidden > 0) {{
          unreadWhileHidden = 0;
          document.title = origTitle;
        }}
      }});

      function appendMsg(msg) {{
        if (!msg || !msg.id || seenIds.has(msg.id) || msg.is_internal) return;
        seenIds.add(msg.id);
        transcript.push(msg);
        if (startersEl) startersEl.style.display = 'none';
        if (msg.sender_role === 'owner' && typingEl) typingEl.style.display = 'none';
        if (seenEl && msg.sender_role === 'owner') seenEl.style.display = 'none';
        var row = document.createElement('div');
        row.className = 'msgr-row ' + (msg.sender_role === 'visitor' ? 'visitor' : 'owner');
        if (msg.sender_role !== 'visitor') {{
          var ava = document.createElement('div');
          ava.className = 'msgr-mini-ava';
          ava.textContent = initials;
          row.appendChild(ava);
        }}
        var col = document.createElement('div');
        var bubble = document.createElement('div');
        bubble.className = 'msgr-bubble';
        bubble.textContent = msg.body;
        var ts = document.createElement('div');
        ts.className = 'msgr-time';
        try {{ ts.textContent = new Date(msg.created_at).toLocaleTimeString([], {{ hour: '2-digit', minute: '2-digit' }}); }} catch (e) {{}}
        col.appendChild(bubble);
        col.appendChild(ts);
        row.appendChild(col);
        logEl.appendChild(row);
        logEl.scrollTop = logEl.scrollHeight;
      }}

      function markSeen() {{
        if (!state.threadId || !state.visitorToken) return;
        unreadWhileHidden = 0;
        document.title = origTitle;
        void fetch('/v1/cms/sites/' + encodeURIComponent(slug) + '/chat/threads/' + encodeURIComponent(state.threadId) + '/seen', {{
          method: 'POST',
          headers: {{ 'content-type': 'application/json' }},
          body: JSON.stringify({{ visitor_token: state.visitorToken }})
        }}).catch(function() {{}});
      }}

      function updateCsatBar(status, rating) {{
        var csatEl = document.getElementById('msgr-csat');
        var csatLbl = document.getElementById('msgr-csat-label');
        if (!csatEl) return;
        csatEl.style.display = status === 'resolved' ? 'flex' : 'none';
        if (csatLbl && typeof rating === 'number') {{
          csatLbl.textContent = rating >= 4 ? 'Thanks for your feedback! 👍' : 'Thanks for the feedback — we will improve.';
        }}
      }}

      function applyPresence(online) {{
        var dot = document.getElementById('msgr-ava-dot');
        var sub = document.getElementById('msgr-sub-text');
        if (dot) dot.style.background = online ? '#22c55e' : '#f59e0b';
        if (sub) sub.textContent = online
          ? 'Active now · Owner online'
          : 'Away · Leave your email and we will reply';
      }}

      var typingClearTimer = null;
      function emitTyping(isTyping) {{
        if (!state.threadId || !state.visitorToken) return;
        void fetch('/v1/cms/sites/' + encodeURIComponent(slug) + '/chat/typing', {{
          method: 'POST',
          headers: {{ 'content-type': 'application/json' }},
          body: JSON.stringify({{
            thread_id: state.threadId,
            visitor_token: state.visitorToken,
            is_typing: !!isTyping
          }})
        }}).catch(function() {{}});
      }}

      function connectSse() {{
        if (!state.threadId || !state.visitorToken || typeof EventSource === 'undefined') return;
        if (es) es.close();
        var url = '/v1/cms/sites/' + encodeURIComponent(slug) + '/chat/events?thread_id=' + encodeURIComponent(state.threadId) + '&visitor_token=' + encodeURIComponent(state.visitorToken);
        es = new EventSource(url);
        es.onopen = function() {{ statusEl.textContent = 'Live'; }};
        es.addEventListener('message', function(ev) {{
          try {{
            var m = JSON.parse(ev.data);
            appendMsg(m);
            if (m && m.sender_role === 'owner' && !m.is_internal) {{
              playChime();
              if (document.hidden) {{
                unreadWhileHidden += 1;
                document.title = '(' + unreadWhileHidden + ') ' + origTitle;
              }}
              var drawer = document.getElementById('msgr-float-drawer');
              if (drawer && drawer.style.display === 'none') {{
                window.dispatchEvent(new CustomEvent('galxai:msgr-unread'));
              }} else {{
                markSeen();
              }}
            }}
          }} catch (e) {{}}
        }});
        es.addEventListener('typing', function(ev) {{
          try {{
            var sig = JSON.parse(ev.data);
            if (sig.sender_role === 'owner' && typingEl) {{
              typingEl.style.display = sig.is_typing ? 'block' : 'none';
            }}
          }} catch (e) {{}}
        }});
        es.addEventListener('seen', function(ev) {{
          try {{
            var sig = JSON.parse(ev.data);
            if (sig.viewer_role === 'owner' && seenEl) {{
              seenEl.textContent = 'Seen ✓';
              seenEl.style.display = 'block';
            }}
          }} catch (e) {{}}
        }});
        es.addEventListener('status', function(ev) {{
          try {{
            var sig = JSON.parse(ev.data);
            updateCsatBar(sig.status, null);
          }} catch (e) {{}}
        }});
        es.addEventListener('presence', function(ev) {{
          try {{
            var sig = JSON.parse(ev.data);
            applyPresence(!!sig.online);
          }} catch (e) {{}}
        }});
        es.onerror = function() {{ statusEl.textContent = 'Reconnecting…'; }};
      }}

      async function hydrate() {{
        if (!state.threadId || !state.visitorToken) return;
        try {{
          var res = await fetch('/v1/cms/sites/' + encodeURIComponent(slug) + '/chat/threads/' + encodeURIComponent(state.threadId) + '?visitor_token=' + encodeURIComponent(state.visitorToken));
          if (!res.ok) return;
          var data = await res.json();
          (data.messages || []).forEach(appendMsg);
          if (data.thread) {{
            if (data.thread.topic) {{ state.topic = data.thread.topic; highlightTopic(state.topic); }}
            updateCsatBar(data.thread.status, data.thread.csat_rating);
          }}
          if (seenEl && data.thread && (data.messages || []).some(function(m) {{ return m.sender_role === 'visitor'; }})) {{
            seenEl.textContent = data.thread.unread_owner_count === 0 ? 'Seen ✓' : 'Delivered';
            seenEl.style.display = 'block';
          }}
          var drawer = document.getElementById('msgr-float-drawer');
          if (!drawer || drawer.style.display !== 'none') markSeen();
          connectSse();
        }} catch (e) {{}}
      }}

      async function sendText(body) {{
        var trimmed = (body || '').trim();
        if (!trimmed) return;
        sendEl.disabled = true;
        if (typingClearTimer) clearTimeout(typingClearTimer);
        emitTyping(false);
        try {{
          var res = await fetch('/v1/cms/sites/' + encodeURIComponent(slug) + '/chat/messages', {{
            method: 'POST',
            headers: {{ 'content-type': 'application/json' }},
            body: JSON.stringify({{
              thread_id: state.threadId,
              visitor_token: state.visitorToken,
              sender_name: nameEl.value.trim() || undefined,
              visitor_email: emailEl ? (emailEl.value.trim() || undefined) : undefined,
              visitor_locale: document.documentElement.lang || undefined,
              source_page: window.location.pathname + window.location.search,
              topic: state.topic || 'General',
              visited_pages: trail,
              body: trimmed
            }})
          }});
          if (!res.ok) throw new Error('Send failed');
          var data = await res.json();
          var isNew = !state.threadId;
          state.threadId = data.thread.thread_id;
          state.visitorToken = data.visitor_token || state.visitorToken;
          state.visitorName = nameEl.value.trim();
          state.visitorEmail = emailEl ? emailEl.value.trim() : '';
          try {{ localStorage.setItem(storageKey, JSON.stringify(state)); }} catch (e) {{}}
          appendMsg(data.message);
          if (data.auto_reply) appendMsg(data.auto_reply);
          if (seenEl) {{ seenEl.textContent = 'Delivered'; seenEl.style.display = 'block'; }}
          inputEl.value = '';
          inputEl.style.height = 'auto';
          if (isNew) connectSse();
        }} catch (e) {{
          statusEl.textContent = 'Retry send';
        }} finally {{
          sendEl.disabled = false;
          inputEl.focus();
        }}
      }}

      var exportBtn = document.getElementById('msgr-export-btn');
      if (exportBtn) {{
        exportBtn.addEventListener('click', function() {{
          var lines = transcript.map(function(m) {{
            return '[' + m.created_at + '] ' + m.sender_name + ' (' + m.sender_role + '): ' + m.body;
          }});
          var blob = new Blob([lines.join('\n') || 'No messages yet.'], {{ type: 'text/plain;charset=utf-8' }});
          var a = document.createElement('a');
          a.href = URL.createObjectURL(blob);
          a.download = slug + '-chat-transcript.txt';
          a.click();
        }});
      }}

      var lastTypedAt = 0;
      inputEl.addEventListener('input', function() {{
        inputEl.style.height = 'auto';
        inputEl.style.height = Math.min(inputEl.scrollHeight, 92) + 'px';
        var hasText = inputEl.value.trim().length > 0;
        var now = Date.now();
        if (hasText && now - lastTypedAt >= 1200) {{
          lastTypedAt = now;
          emitTyping(true);
        }}
        if (typingClearTimer) clearTimeout(typingClearTimer);
        typingClearTimer = setTimeout(function() {{ emitTyping(false); }}, 2500);
      }});
      inputEl.addEventListener('keydown', function(e) {{
        if (e.key === 'Enter' && !e.shiftKey) {{
          e.preventDefault();
          void sendText(inputEl.value);
        }}
      }});
      inputEl.addEventListener('blur', function() {{ emitTyping(false); }});
      if (likeEl) {{
        likeEl.addEventListener('click', function() {{ void sendText('👍'); }});
      }}

      root.querySelectorAll('[data-csat]').forEach(function(btn) {{
        btn.addEventListener('click', async function() {{
          if (!state.threadId || !state.visitorToken) return;
          var rating = Number(btn.getAttribute('data-csat') || '5');
          var noteEl = document.getElementById('msgr-csat-note');
          try {{
            var r = await fetch('/v1/cms/sites/' + encodeURIComponent(slug) + '/chat/threads/' + encodeURIComponent(state.threadId) + '/csat', {{
              method: 'POST',
              headers: {{ 'content-type': 'application/json' }},
              body: JSON.stringify({{
                visitor_token: state.visitorToken,
                rating: rating,
                comment: noteEl ? (noteEl.value.trim() || undefined) : undefined
              }})
            }});
            if (r.ok) updateCsatBar('resolved', rating);
          }} catch (e) {{}}
        }});
      }});
      window.addEventListener('galxai:msgr-opened', markSeen);
      formEl.addEventListener('submit', function(e) {{
        e.preventDefault();
        void sendText(inputEl.value);
      }});
      root.querySelectorAll('[data-starter]').forEach(function(btn) {{
        btn.addEventListener('click', function() {{
          void sendText(btn.getAttribute('data-starter'));
        }});
      }});
      async function syncPresence() {{
        try {{
          var pRes = await fetch('/v1/cms/sites/' + encodeURIComponent(slug) + '/chat/presence');
          if (!pRes.ok) return;
          var pData = await pRes.json();
          applyPresence(!!pData.online);
        }} catch (e) {{}}
      }}
      void syncPresence();
      void hydrate();
    }})();
  </script>
</section>"##
    )
}

/// Renders a site-wide interactive floating Messenger drawer + launcher button in English.
#[allow(dead_code)]
pub fn render_floating_messenger_launcher_html(site_title: &str, slug: &str) -> String {
    render_floating_messenger_launcher_html_with_ui(site_title, slug, &ui_strings_for_locale("en"))
}

/// Renders a localized floating Messenger drawer + launcher button on non-contact pages.
pub fn render_floating_messenger_launcher_html_with_ui(
    site_title: &str,
    slug: &str,
    ui: &CmsUiStrings,
) -> String {
    let safe_slug = escape_html(slug);
    let safe_title = escape_html(site_title);
    let safe_chat_btn = escape_html(ui.messenger_chat_btn);
    let chat_btn_json = crate::plumbing::html::safe_script_json(ui.messenger_chat_btn);
    let inner_widget = render_contact_messenger_html_with_ui(site_title, slug, ui);
    format!(
        r##"<div id="msgr-float-root" data-msgr-float-slug="{safe_slug}" style="position:fixed;right:20px;bottom:20px;z-index:50;display:flex;flex-direction:column;align-items:flex-end;gap:10px;">
  <div id="msgr-float-drawer" role="dialog" aria-modal="false" aria-label="Chat live with {safe_title}" style="display:none;width:min(395px,calc(100vw - 24px));max-height:82vh;overflow:auto;border-radius:18px;box-shadow:0 24px 60px rgba(0,0,0,0.32);">
    {inner_widget}
  </div>
  <div id="msgr-float-tease" style="display:none;align-items:center;gap:8px;max-width:260px;padding:8px 12px;border-radius:14px;background:var(--cms-card, #ffffff);color:var(--cms-text, #0f172a);border:1px solid rgba(128,128,128,0.22);box-shadow:0 12px 30px rgba(0,0,0,0.16);font-size:12px;">
    <button type="button" id="msgr-tease-open" style="background:none;border:none;color:inherit;text-align:left;cursor:pointer;padding:0;font:inherit;">👋 Have a question about {safe_title}? Chat with us live.</button>
    <button type="button" id="msgr-tease-dismiss" aria-label="Dismiss greeting" style="background:none;border:none;color:inherit;opacity:0.55;cursor:pointer;font-size:13px;padding:0 2px;">✕</button>
  </div>
  <div style="display:flex;align-items:center;gap:8px;">
    <a href="/v1/cms/sites/{safe_slug}/pages/contact" aria-label="Open full Contact page" style="font-size:11px;font-weight:600;padding:6px 10px;border-radius:9999px;background:rgba(15,23,42,0.8);color:#fff;text-decoration:none;backdrop-filter:blur(6px);">Contact Page ↗</a>
    <button type="button" id="msgr-float-toggle" aria-expanded="false" aria-controls="msgr-float-drawer" style="display:inline-flex;align-items:center;gap:8px;padding:11px 18px;border-radius:9999px;border:none;background:#0084ff;color:#ffffff;font-size:13px;font-weight:700;cursor:pointer;box-shadow:0 12px 28px rgba(0,132,255,0.38);"><span>{safe_chat_btn}</span><span id="msgr-float-badge" style="display:none;min-width:18px;height:18px;padding:0 5px;border-radius:9999px;background:#ef4444;color:#fff;font-size:11px;line-height:18px;text-align:center;">0</span></button>
  </div>
  <script>
    (function() {{
      var root = document.getElementById('msgr-float-root');
      var toggle = document.getElementById('msgr-float-toggle');
      var drawer = document.getElementById('msgr-float-drawer');
      var badge = document.getElementById('msgr-float-badge');
      var tease = document.getElementById('msgr-float-tease');
      var teaseOpen = document.getElementById('msgr-tease-open');
      var teaseDismiss = document.getElementById('msgr-tease-dismiss');
      var slug = root ? root.getAttribute('data-msgr-float-slug') : '';
      var teaseKey = 'galxai_msgr_teased_' + slug;
      var unread = 0;
      if (!toggle || !drawer) return;
      function dismissTease() {{
        if (tease) tease.style.display = 'none';
        try {{ sessionStorage.setItem(teaseKey, '1'); }} catch (e) {{}}
      }}
      function setOpen(open) {{
        drawer.style.display = open ? 'block' : 'none';
        toggle.setAttribute('aria-expanded', open ? 'true' : 'false');
        toggle.firstChild.textContent = open ? '✕ Close' : {chat_btn_json};
        if (open) {{
          dismissTease();
          unread = 0;
          if (badge) {{ badge.style.display = 'none'; badge.textContent = '0'; }}
          window.dispatchEvent(new CustomEvent('galxai:msgr-opened'));
        }}
      }}
      window.addEventListener('galxai:msgr-unread', function() {{
        unread += 1;
        if (badge) {{ badge.textContent = String(unread); badge.style.display = 'inline-block'; }}
      }});
      toggle.addEventListener('click', function() {{
        setOpen(drawer.style.display === 'none');
      }});
      if (teaseOpen) teaseOpen.addEventListener('click', function() {{ setOpen(true); }});
      if (teaseDismiss) teaseDismiss.addEventListener('click', dismissTease);
      document.addEventListener('keydown', function(e) {{
        if (e.key === 'Escape' && drawer.style.display !== 'none') setOpen(false);
      }});
      try {{
        if (tease && !sessionStorage.getItem(teaseKey)) {{
          setTimeout(function() {{
            if (drawer.style.display === 'none' && !sessionStorage.getItem(teaseKey)) {{
              tease.style.display = 'flex';
            }}
          }}, 2500);
        }}
      }} catch (e) {{}}
    }})();
  </script>
</div>"##
    )
}
