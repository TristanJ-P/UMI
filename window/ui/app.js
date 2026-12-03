const invoke = window.__TAURI__.core.invoke;

const LANG_KEY = "umi-lang";
const STRIP_KEY = "umi-strip";

let strings = null;
let editing = null;
let lastPage = null;
let lastPackRaw = "";
let copyPopupTimer = null;
let lang = readLang();
let stripAside = readStripAside();

const buttons = [
  ["copy-me", "copy_me", "me", "copy"],
  ["download-me", "download_me", "me", "download"],
  ["copy-work", "copy_work", "work", "copy"],
  ["download-work", "download_work", "work", "download"],
  ["copy-both", "copy_both", "both", "copy"],
  ["download-both", "download_both", "both", "download"],
];

document.getElementById("lang-en").addEventListener("click", () => setLang("en"));
document.getElementById("lang-ja").addEventListener("click", () => setLang("ja"));
document.getElementById("strip-toggle").addEventListener("click", toggleStripAside);
document.getElementById("suggest-form").addEventListener("submit", holdSuggestion);
document.getElementById("grant-propose-form").addEventListener("submit", proposeWithGrant);
document.getElementById("editor").addEventListener("submit", async (event) => {
  event.preventDefault();
  if (editing !== null) {
    return;
  }
  const tag = document.getElementById("tag").value;
  const body = document.getElementById("body").value;
  const page = await call("add_item", { tag, body });
  if (!page.ok) {
    showError(page.error, "save");
    return;
  }
  document.getElementById("body").value = "";
  apply(page);
  await copyPackAfterSave(tag);
});

document.getElementById("cancel").addEventListener("click", () => {
  document.getElementById("body").value = "";
  paintCancelVisibility();
  paintSave();
});

document.getElementById("body").addEventListener("input", paintCancelVisibility);

document.getElementById("export-all").addEventListener("click", exportAll);
document.getElementById("backup").addEventListener("click", backUp);
document.getElementById("delete-all").addEventListener("click", removeAll);
document.getElementById("grant-form").addEventListener("submit", createGrant);
document.getElementById("grant-revoke-all").addEventListener("click", revokeAllGrants);
document.getElementById("copy-lines").addEventListener("click", copyLines);

for (const [id, key, kind, action] of buttons) {
  document.getElementById(id).addEventListener("click", () => {
    if (action === "copy") {
      copyPack(kind);
    } else {
      savePack(kind);
    }
  });
}

boot();

async function boot() {
  paintLangToggle();
  paintStripAside();
  paintBuildVersion();
  apply(await call("snapshot", {}));
}

// A quiet build number in the corner, so an update can be told apart from the
// build before it. It is a plain number, so there is nothing to translate, and
// it stays hidden if the window cannot read its own version.
async function paintBuildVersion() {
  const node = document.getElementById("build-version");
  try {
    const version = await invoke("build_version", {});
    if (!version) {
      return;
    }
    node.textContent = "v" + version;
    node.hidden = false;
  } catch (_err) {
    // The number is a convenience, not part of the app.
  }
}

async function call(name, args) {
  try {
    return JSON.parse(await invoke(name, args));
  } catch (_err) {
    return { ok: false, error: "io" };
  }
}

function apply(page) {
  lastPage = page;
  if (page.strings) {
    strings = page.strings;
    paintChrome(page);
  }
  document.getElementById("path").textContent = page.path || "";
  setUnlocked(!!page.ok);
  if (!page.ok) {
    showError(page.error, "open");
    document.getElementById("items").replaceChildren();
    document.getElementById("empty").textContent = "";
    document.getElementById("empty-intro").hidden = true;
    document.getElementById("suggestions").replaceChildren();
    document.getElementById("suggest-empty").textContent = "";
    paintPackCounts([]);
    return;
  }
  clearError();
  document.getElementById("path").textContent = page.path || "";
  paintItems(page.items || []);
  paintSuggestions(page.suggestions || []);
  paintGrants(page.grants || []);
  paintReads(page.reads || []);
  paintPackCounts(page.items || []);
}

function paintChrome(page) {
  const title = line("window_title");
  document.title = title || "UMI";
  document.getElementById("brand-mark").textContent = title;
  pair("brand-tagline", "brand_tagline");
  paintLangToggle();
  paintStripAside();
  paintFileNote(page);
  pair("how-this-works", "how_this_works");
  pair("same-file", "same_file");
  pair("delete-note", "delete_note");
  pair("warning", "warning");
  pair("memory-heading", "memory_heading");
  pair("suggest-heading", "suggest_heading");
  pair("suggest-help-label", "suggest_help");
  pair("suggest-compose-label", "suggest_compose");
  pair("suggest-note", "suggest_note");
  pair("suggest-tag-label", "tag_label");
  pair("suggest-text-label", "text_label");
  pair("suggest-add", "suggest_add");
  fillSuggestSelect();
  pair("items-heading", "items_heading");
  pair("empty-intro", "empty_intro");
  pair("tag-label", "tag_label");
  pair("text-label", "text_label");
  pair("cancel", "cancel_edit");
  fillSelect();
  paintSave();
  paintCancelVisibility();
  pair("keep-heading", "keep_heading");
  pair("export-all", "export_all");
  pair("export-warning", "export_warning");
  pair("backup", "backup_button");
  pair("backup-note", "backup_note");
  pair("delete-all", "delete_all");
  pair("packs-heading", "packs_heading");
  pair("packs-help-label", "packs_help");
  pair("pack-path-note", "pack_path_note");
  pair("pack-warning", "warning");
  pair("grant-heading", "grant_heading");
  pair("grant-advanced-label", "grant_advanced");
  pair("grant-paste", "grant_paste_manual");
  pair("grant-listen", "mcp_listen");
  pair("grant-origin", "mcp_origin");
  pair("grant-config", "mcp_config");
  pair("paste-only", "paste_only");
  pair("copy-lines", "copy_lines");
  pair("grant-propose-note", "grant_propose_note");
  pair("grant-propose-token-label", "grant_propose_token");
  pair("grant-propose-tag-label", "tag_label");
  pair("grant-propose-text-label", "text_label");
  pair("grant-propose", "grant_propose");
  fillGrantProposeSelect();
  pair("grant-revoke-note", "grant_revoke_note");
  pair("grant-read-only", "grant_read_only");
  pair("grant-name-label", "grant_name_label");
  pair("grant-scope-label", "grant_scope_label");
  pair("grant-expiry-label", "grant_expiry_label");
  pair("grant-turn-on", "grant_turn_on");
  pair("grant-revoke-all", "grant_revoke_all");
  pair("grant-log-heading", "grant_log_heading");
  fillGrantSelects();
  for (const [id, key] of buttons) {
    pair(id, key);
  }
}

function paintFileNote(page) {
  const detail = document.getElementById("file-detail");
  detail.textContent = "";
  if (!page.ok) {
    // Unlock/open failures go only to #error so the banner is not doubled.
    document.getElementById("file-note").textContent = "";
  } else if (!page.encrypted) {
    pair("file-note", "could_not_open");
  } else if (page.wrap === "dpapi") {
    pair("file-note", "status_ready_dpapi");
    pair("file-detail", "file_encrypted_dpapi");
  } else if (page.wrap === "file") {
    pair("file-note", "status_ready_file");
    pair("file-detail", "file_encrypted_file");
  } else {
    pair("file-note", "status_ready_session");
    pair("file-detail", "file_encrypted_session");
  }
  const leftover = document.getElementById("leftover");
  leftover.replaceChildren();
  if (page.plaintext_leftover) {
    leftover.append(document.createTextNode(line("plaintext_leftover")));
    leftover.append(document.createElement("br"));
    const path = document.createElement("span");
    path.textContent = page.plaintext_leftover;
    leftover.append(path);
  }
}

function paintSave() {
  pair("save", "add_item");
  document.getElementById("editor").hidden = editing !== null;
}

function paintCancelVisibility() {
  const cancel = document.getElementById("cancel");
  const body = document.getElementById("body");
  cancel.hidden = !body.value.trim();
}

function setUnlocked(ok) {
  const ids = [
    "tag",
    "body",
    "save",
    "cancel",
    "export-all",
    "delete-all",
    "copy-me",
    "copy-work",
    "copy-both",
    "download-me",
    "download-work",
    "download-both",
    "grant-name",
    "grant-scope",
    "grant-expiry",
    "grant-turn-on",
    "grant-revoke-all",
    "copy-lines",
    "grant-propose-token",
    "grant-propose-tag",
    "grant-propose-body",
    "grant-propose",
    "suggest-tag",
    "suggest-body",
    "suggest-add",
  ];
  for (const id of ids) {
    const node = document.getElementById(id);
    if (node) {
      node.disabled = !ok;
    }
  }
}

function formatWhen(ms) {
  try {
    return new Date(ms).toLocaleString(lang === "ja" ? "ja-JP" : "en-GB", {
      dateStyle: "medium",
      timeStyle: "short",
    });
  } catch (_err) {
    return new Date(ms).toISOString();
  }
}

function paintPackCounts(items) {
  const me = items.filter((item) => item.tag !== "work").length;
  const work = items.filter((item) => item.tag === "work").length;
  const both = items.length;
  setPackCount("pack-count-me", "pack_name_me", me);
  setPackCount("pack-count-work", "pack_name_work", work);
  setPackCount("pack-count-both", "pack_name_both", both);
}

function setPackCount(id, nameKey, count) {
  const node = document.getElementById(id);
  if (!node) {
    return;
  }
  if (!strings) {
    node.textContent = "";
    return;
  }
  node.textContent = line(nameKey) + " · " + String(count) + " " + line("pack_item_count");
}

function fillSuggestSelect() {
  const select = document.getElementById("suggest-tag");
  const current = select.value || "me";
  select.replaceChildren();
  for (const [value, key] of [["me", "tag_me"], ["work", "tag_work"]]) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = line(key);
    select.append(option);
  }
  select.value = current;
}

function fillSelect() {
  const select = document.getElementById("tag");
  const current = select.value || "me";
  select.replaceChildren();
  for (const [value, key] of [["me", "tag_me"], ["work", "tag_work"]]) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = line(key);
    select.append(option);
  }
  select.value = current;
}

function paintItems(items) {
  const list = document.getElementById("items");
  const empty = document.getElementById("empty");
  const intro = document.getElementById("empty-intro");
  list.replaceChildren();
  if (items.length === 0) {
    empty.hidden = true;
    empty.textContent = "";
    intro.hidden = false;
    pair("empty-intro", "empty_intro");
    paintSave();
    paintCancelVisibility();
    return;
  }
  empty.hidden = true;
  empty.textContent = "";
  intro.hidden = true;
  for (const item of items) {
    const block = document.createElement("div");
    block.className = "item";
    if (editing === item.id) {
      const tagLabel = document.createElement("label");
      tagLabel.textContent = line("tag_label");
      const tag = document.createElement("select");
      for (const [value, key] of [["me", "tag_me"], ["work", "tag_work"]]) {
        const option = document.createElement("option");
        option.value = value;
        option.textContent = line(key);
        tag.append(option);
      }
      tag.value = item.tag;
      const textLabel = document.createElement("label");
      textLabel.textContent = line("text_label");
      const body = document.createElement("textarea");
      body.value = item.body;
      const row = document.createElement("p");
      row.className = "row";
      const save = document.createElement("button");
      save.type = "button";
      save.className = "btn btn-primary";
      save.textContent = line("save_item");
      save.addEventListener("click", () => saveInlineEdit(item.id, tag.value, body.value));
      const cancel = document.createElement("button");
      cancel.type = "button";
      cancel.className = "btn btn-quiet";
      cancel.textContent = line("cancel_edit");
      cancel.addEventListener("click", cancelInlineEdit);
      row.append(save, cancel);
      block.append(tagLabel, tag, textLabel, body, row);
    } else {
      const tag = document.createElement("div");
      tag.className = "tag-chip " + (item.tag === "work" ? "tag-chip-work" : "tag-chip-me");
      tag.textContent = line(item.tag === "work" ? "tag_work" : "tag_me");
      const body = document.createElement("div");
      body.textContent = item.body;
      const when = document.createElement("div");
      when.className = "meta";
      when.textContent = line("updated_label") + " " + formatWhen(item.updated_unix_ms);
      const edit = document.createElement("button");
      edit.type = "button";
      edit.className = "item-edit";
      edit.textContent = line("edit_item");
      edit.addEventListener("click", () => startEdit(item));
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "item-delete";
      remove.textContent = line("delete_item");
      remove.addEventListener("click", () => removeItem(item.id));
      block.append(tag, body, when, edit, remove);
    }
    list.append(block);
  }
  paintSave();
  paintCancelVisibility();
}

function paintSuggestions(suggestions) {
  const list = document.getElementById("suggestions");
  const empty = document.getElementById("suggest-empty");
  const compose = document.getElementById("suggest-compose");
  const badge = document.getElementById("suggest-badge");
  const panel = document.getElementById("suggest-panel");
  list.replaceChildren();
  if (suggestions.length === 0) {
    empty.hidden = true;
    empty.textContent = "";
    badge.hidden = true;
    badge.textContent = "";
    if (compose && !document.getElementById("suggest-body").value) {
      compose.open = false;
    }
    if (panel && !document.getElementById("suggest-body").value) {
      panel.open = false;
    }
    return;
  }
  empty.hidden = true;
  empty.textContent = "";
  badge.hidden = false;
  badge.textContent = line("suggest_badge").replace("{n}", String(suggestions.length));
  if (panel) {
    panel.open = true;
  }
  for (const suggestion of suggestions) {
    const block = document.createElement("div");
    block.className = "suggestion";
    const tag = document.createElement("div");
    tag.className = "tag-chip " + (suggestion.tag === "work" ? "tag-chip-work" : "tag-chip-me");
    tag.textContent = line(suggestion.tag === "work" ? "tag_work" : "tag_me");
    const body = document.createElement("div");
    body.textContent = suggestion.body;
    const pending = document.createElement("div");
    pending.className = "meta";
    pending.textContent = line("suggest_pending");
    const approve = document.createElement("button");
    approve.type = "button";
    approve.className = "btn btn-quiet";
    approve.textContent = line("suggest_approve");
    approve.addEventListener("click", () => approveSuggestion(suggestion.id));
    const reject = document.createElement("button");
    reject.type = "button";
    reject.className = "suggestion-reject";
    reject.textContent = line("suggest_reject");
    reject.addEventListener("click", () => rejectSuggestion(suggestion.id));
    block.append(tag, body, pending, approve, reject);
    list.append(block);
  }
}

async function holdSuggestion(event) {
  event.preventDefault();
  const tag = document.getElementById("suggest-tag").value;
  const body = document.getElementById("suggest-body").value;
  const page = await call("suggest_addition", { tag, body });
  if (!page.ok) {
    showError(page.error, "suggest");
    return;
  }
  document.getElementById("suggest-body").value = "";
  apply(page);
}

async function approveSuggestion(id) {
  const page = await call("approve_suggestion", { id });
  if (!page.ok) {
    showError(page.error, "approve");
    return;
  }
  apply(page);
}

async function rejectSuggestion(id) {
  const page = await call("reject_suggestion", { id });
  if (!page.ok) {
    showError(page.error, "reject");
    return;
  }
  apply(page);
}

async function proposeWithGrant(event) {
  event.preventDefault();
  const token = document.getElementById("grant-propose-token").value;
  const tag = document.getElementById("grant-propose-tag").value;
  const body = document.getElementById("grant-propose-body").value;
  const page = await call("propose_with_grant", { token, tag, body });
  if (!page.ok) {
    showError(page.error, "propose");
    return;
  }
  document.getElementById("grant-propose-body").value = "";
  apply(page);
}

function fillGrantProposeSelect() {
  const select = document.getElementById("grant-propose-tag");
  const current = select.value || "me";
  select.replaceChildren();
  for (const [value, key] of [["me", "tag_me"], ["work", "tag_work"]]) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = line(key);
    select.append(option);
  }
  select.value = current;
}

function startEdit(item) {
  editing = item.id;
  document.getElementById("body").value = "";
  if (lastPage) {
    paintItems(lastPage.items || []);
  } else {
    paintSave();
  }
}

function cancelInlineEdit() {
  editing = null;
  if (lastPage) {
    paintItems(lastPage.items || []);
  } else {
    paintSave();
  }
}

async function saveInlineEdit(id, tag, body) {
  const page = await call("edit_item", { id, tag, body });
  if (!page.ok) {
    showError(page.error, "save");
    return;
  }
  editing = null;
  apply(page);
  await copyPackAfterSave(tag);
}

async function removeItem(id) {
  const question = line("confirm_delete");
  if (!window.confirm(question)) {
    return;
  }
  const page = await call("delete_item", { id });
  if (!page.ok) {
    showError(page.error, "delete");
    return;
  }
  if (editing === id) {
    editing = null;
  }
  apply(page);
}

function fillGrantSelects() {
  fillFixedSelect("grant-scope", [
    ["me", "tag_me"],
    ["work", "tag_work"],
    ["both", "pack_name_both"],
  ]);
  fillFixedSelect("grant-expiry", [
    ["hour", "grant_hour"],
    ["day", "grant_day"],
    ["week", "grant_week"],
    ["month", "grant_month"],
    ["never", "grant_never"],
  ]);
}

function fillFixedSelect(id, pairs) {
  const select = document.getElementById(id);
  const current = select.value || pairs[0][0];
  select.replaceChildren();
  for (const [value, key] of pairs) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = line(key);
    select.append(option);
  }
  select.value = current;
}

function paintGrants(grants) {
  const list = document.getElementById("grants");
  list.replaceChildren();
  for (const grant of grants) {
    const block = document.createElement("div");
    block.className = "item";
    const name = document.createElement("div");
    name.textContent = grant.name;
    const scope = document.createElement("div");
    scope.textContent = line(scopeKey(grant.scope));
    const access = document.createElement("div");
    access.className = "meta";
    access.textContent = line("grant_read_only");
    const expiry = document.createElement("div");
    expiry.className = "meta";
    expiry.textContent = grant.expires_unix_ms === null
      ? line("grant_never")
      : line("grant_expiry_label") + "\n" + formatWhen(grant.expires_unix_ms);
    const used = document.createElement("div");
    used.className = "meta";
    used.textContent = grant.last_used_unix_ms === null
      ? line("grant_never_used")
      : line("grant_last_used") + "\n" + formatWhen(grant.last_used_unix_ms);
    block.append(name, scope, access, expiry, used);
    if (grant.revoked) {
      const state = document.createElement("div");
      state.textContent = line("grant_revoked");
      block.append(state);
    } else {
      if (grant.expires_unix_ms !== null && Date.now() >= grant.expires_unix_ms) {
        const state = document.createElement("div");
        state.textContent = line("grant_expired");
        block.append(state);
      }
      for (const kind of readKinds(grant.scope)) {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = line(readKey(kind));
        button.addEventListener("click", () => readGrant(grant.id, kind));
        block.append(button);
      }
      const revoke = document.createElement("button");
      revoke.type = "button";
      revoke.textContent = line("grant_revoke");
      revoke.addEventListener("click", () => revokeGrant(grant.id));
      block.append(revoke);
    }
    list.append(block);
  }
}

function paintReads(reads) {
  const list = document.getElementById("grant-log");
  const empty = document.getElementById("grant-log-empty");
  list.replaceChildren();
  if (reads.length === 0) {
    pair("grant-log-empty", "grant_log_empty");
    empty.hidden = false;
    return;
  }
  empty.hidden = true;
  empty.textContent = "";
  for (const entry of reads) {
    const block = document.createElement("div");
    block.className = "item";
    const who = document.createElement("div");
    who.textContent = entry.grant_name;
    const pack = document.createElement("div");
    pack.textContent = line(readKey(entry.pack));
    const when = document.createElement("div");
    when.className = "meta";
    when.textContent = formatWhen(entry.read_unix_ms);
    block.append(who, pack, when);
    list.append(block);
  }
}

function scopeKey(scope) {
  if (scope === "work") return "tag_work";
  if (scope === "both") return "pack_name_both";
  return "tag_me";
}

function readKey(kind) {
  if (kind === "work") return "grant_read_work";
  if (kind === "both") return "grant_read_both";
  return "grant_read_me";
}

function readKinds(scope) {
  if (scope === "work") return ["work"];
  if (scope === "both") return ["me", "work", "both"];
  return ["me"];
}

async function createGrant(event) {
  event.preventDefault();
  const name = document.getElementById("grant-name").value;
  const scope = document.getElementById("grant-scope").value;
  const expiry = document.getElementById("grant-expiry").value;
  const page = await call("create_grant", { name, scope, expiry });
  if (!page.ok) {
    showError(page.error, "grant");
    return;
  }
  document.getElementById("grant-name").value = "";
  apply(page);
  if (page.token) {
    document.getElementById("grants-panel").open = true;
    const keyBox = document.getElementById("grant-key-box");
    keyBox.hidden = false;
    document.getElementById("grant-token").textContent =
      line("grant_token_once") + "\n" + page.token;
    document.getElementById("paste-lines").textContent = pasteLines(page.token, scope);
    document.getElementById("grant-propose-token").value = page.token;
  }
}

function pasteLines(token, scope) {
  const origin = line("mcp_origin");
  const pack = scope === "work" || scope === "both" ? scope : "me";
  return "origin: " + origin + "\ntoken: " + token + "\npack: " + pack + "\n";
}

async function copyLines() {
  const body = document.getElementById("paste-lines").textContent;
  if (!body) {
    return;
  }
  try {
    await navigator.clipboard.writeText(body);
    document.getElementById("paste-note").textContent = line("copied_lines");
    showCopiedPopup("copied_lines");
    clearError();
  } catch (_err) {
    document.getElementById("paste-note").textContent = "";
    showError("clipboard_failed", "copy");
  }
}

async function revokeGrant(id) {
  const page = await call("revoke_grant", { id });
  if (!page.ok) {
    showError(page.error, "revoke");
    return;
  }
  apply(page);
}

async function revokeAllGrants() {
  const question = line("grant_revoke_all") + "\n" + line("grant_revoke_note");
  if (!window.confirm(question)) {
    return;
  }
  const page = await call("revoke_all_grants", {});
  if (!page.ok) {
    showError(page.error, "revoke");
    return;
  }
  apply(page);
}

async function readGrant(id, kind) {
  const page = await call("read_grant", { id, kind });
  if (!page.ok) {
    showError(page.error, "read");
    return;
  }
  setPackPreview(page.pack);
  apply(await call("snapshot", {}));
}

async function backUp() {
  const page = await call("backup_memory", {});
  const out = document.getElementById("backup-result");
  out.textContent = "";
  if (!page.ok) {
    showError(page.error, "backup");
    return;
  }
  clearError();
  out.textContent =
    line("backup_done").replace("{path}", page.folder) + "\n" + line("backup_keep");
}

async function exportAll() {
  const page = await call("export_all", {});
  const out = document.getElementById("export-result");
  out.textContent = "";
  if (!page.ok) {
    showError(page.error, "export");
    return;
  }
  clearError();
  out.textContent = line("saved_to") + "\n" + page.path;
}

async function removeAll() {
  const question = line("confirm_delete_all");
  if (!window.confirm(question)) {
    return;
  }
  const page = await call("delete_all", {});
  if (!page.ok) {
    showError(page.error, "delete_all");
    return;
  }
  editing = null;
  document.getElementById("body").value = "";
  setPackPreview("");
  apply(page);
}

async function copyPack(kind) {
  const page = await call("make_pack", { kind });
  if (!page.ok) {
    showError(page.error, "pack");
    return;
  }
  setPackPreview(page.body);
  try {
    await navigator.clipboard.writeText(page.body);
    showCopiedPopup("copied_pack");
    clearError();
  } catch (_err) {
    hideCopiedPopup();
    showError("clipboard_failed", "copy");
  }
}

async function copyPackAfterSave(kind) {
  const page = await call("make_pack", { kind });
  if (!page.ok) {
    showError(page.error, "pack");
    return;
  }
  setPackPreview(page.body);
  try {
    await navigator.clipboard.writeText(page.body);
    showCopiedPopup("copied_on_save");
    clearError();
  } catch (_err) {
    hideCopiedPopup();
    showError("clipboard_failed", "copy");
  }
}

function showCopiedPopup(key) {
  const popup = document.getElementById("copy-popup");
  popup.textContent = line(key);
  popup.hidden = false;
  if (copyPopupTimer !== null) {
    window.clearTimeout(copyPopupTimer);
  }
  copyPopupTimer = window.setTimeout(hideCopiedPopup, 10000);
}

function hideCopiedPopup() {
  if (copyPopupTimer !== null) {
    window.clearTimeout(copyPopupTimer);
    copyPopupTimer = null;
  }
  const popup = document.getElementById("copy-popup");
  popup.hidden = true;
  popup.textContent = "";
}

function setPackPreview(raw) {
  lastPackRaw = raw || "";
  document.getElementById("pack").textContent = packForActiveLang(lastPackRaw);
}

function packForActiveLang(raw) {
  if (!raw || !strings) {
    return raw || "";
  }
  const enWarn = text("warning").en;
  const jaWarn = text("warning").ja;
  const drop = lang === "en" ? jaWarn : enWarn;
  if (!drop) {
    return raw;
  }
  return raw
    .split("\n")
    .filter((row) => row !== drop)
    .join("\n")
    .replace(/\n{3,}/g, "\n\n");
}

async function savePack(kind) {
  const page = await call("save_pack", { kind });
  if (!page.ok) {
    showError(page.error, "write");
    return;
  }
  const saved = document.getElementById("saved");
  saved.textContent = line("saved_to") + "\n" + page.path;
  const made = await call("make_pack", { kind });
  if (made.ok) {
    setPackPreview(made.pack);
  }
}

function showError(code, context) {
  const key = messageKey(code, context);
  pair("error", key);
}

function clearError() {
  document.getElementById("error").textContent = "";
}

function messageKey(code, context) {
  if (code === "no_data_dir" || code === "clipboard_failed") {
    return code;
  }
  if (code === "in_use") return "file_in_use";
  if (code === "migrate") return "could_not_migrate";
  if (code === "backup_no_key") return "backup_no_key";
  if (code === "old_wrap") return "could_not_use_old_file";
  if (code === "key_file_missing") return "could_not_find_key";
  if (code === "seal") return "could_not_unlock";
  if (context === "propose" && code === "revoked") {
    return "grant_propose_refused_revoked";
  }
  if (context === "propose" && code === "expired") {
    return "grant_propose_refused_expired";
  }
  if (context === "propose" && code === "scope") {
    return "grant_propose_refused_scope";
  }
  if (code === "revoked") return "grant_refused_revoked";
  if (code === "expired") return "grant_refused_expired";
  if (code === "scope") return "grant_refused_scope";
  if (context === "grant") return "could_not_grant";
  if (context === "revoke") return "could_not_revoke";
  if (context === "backup") return "could_not_backup";
  if (context === "delete_all") {
    return "could_not_delete_all";
  }
  if (context === "export") {
    return "could_not_export";
  }
  if (context === "delete" || code === "missing_item") {
    return "could_not_delete";
  }
  if (context === "pack") {
    return "could_not_pack";
  }
  if (context === "write") {
    return "could_not_write";
  }
  if (context === "open") {
    return "could_not_open";
  }
  if (context === "suggest") {
    return "could_not_suggest";
  }
  if (context === "propose") {
    return "could_not_propose";
  }
  if (context === "approve") {
    return "could_not_approve";
  }
  if (context === "reject") {
    return "could_not_reject";
  }
  return "could_not_save";
}

function pair(id, key) {
  const node = document.getElementById(id);
  if (!node) {
    return;
  }
  node.textContent = line(key);
}

function line(key) {
  const value = text(key);
  return value[lang] || value.en || "";
}

function text(key) {
  const en = strings && strings.en ? strings.en[key] : "";
  const ja = strings && strings.ja ? strings.ja[key] : "";
  return { en: en || "", ja: ja || "" };
}

function readLang() {
  try {
    const saved = localStorage.getItem(LANG_KEY);
    if (saved === "en" || saved === "ja") {
      return saved;
    }
  } catch (_err) {
    // Preference storage can be blocked; fall through to navigator.
  }
  const nav = (navigator.language || "").toLowerCase();
  return nav.startsWith("ja") ? "ja" : "en";
}

function setLang(next) {
  if (next !== "en" && next !== "ja") {
    return;
  }
  lang = next;
  try {
    localStorage.setItem(LANG_KEY, lang);
  } catch (_err) {
    // Preference storage can be blocked; chrome still switches for this session.
  }
  paintLangToggle();
  if (lastPage) {
    apply(lastPage);
  } else if (strings) {
    paintChrome(lastPage || {});
  }
  if (lastPackRaw) {
    setPackPreview(lastPackRaw);
  }
}

function paintLangToggle() {
  document.getElementById("lang-en").classList.toggle("is-active", lang === "en");
  document.getElementById("lang-ja").classList.toggle("is-active", lang === "ja");
  document.documentElement.lang = lang === "ja" ? "ja" : "en";
}

function readStripAside() {
  try {
    return localStorage.getItem(STRIP_KEY) === "aside";
  } catch (_err) {
    return false;
  }
}

function toggleStripAside() {
  stripAside = !stripAside;
  try {
    localStorage.setItem(STRIP_KEY, stripAside ? "aside" : "shown");
  } catch (_err) {
    // Preference storage can be blocked; chrome still switches for this session.
  }
  paintStripAside();
}

function paintStripAside() {
  document.body.classList.toggle("strip-aside", stripAside);
  const button = document.getElementById("strip-toggle");
  const key = stripAside ? "strip_show" : "strip_hide";
  const fallback = stripAside ? "Show packs" : "Text viewer";
  button.textContent = line(key) || fallback;
  button.setAttribute("aria-pressed", stripAside ? "true" : "false");
}
