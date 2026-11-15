const invoke = window.__TAURI__.core.invoke;

let strings = null;
let editing = null;

const buttons = [
  ["copy-me", "copy_me", "me", "copy"],
  ["download-me", "download_me", "me", "download"],
  ["copy-work", "copy_work", "work", "copy"],
  ["download-work", "download_work", "work", "download"],
  ["copy-both", "copy_both", "both", "copy"],
  ["download-both", "download_both", "both", "download"],
];

document.getElementById("editor").addEventListener("submit", async (event) => {
  event.preventDefault();
  const tag = document.getElementById("tag").value;
  const body = document.getElementById("body").value;
  const page = editing === null
    ? await call("add_item", { tag, body })
    : await call("edit_item", { id: editing, tag, body });
  if (!page.ok) {
    showError(page.error, "save");
    return;
  }
  editing = null;
  document.getElementById("body").value = "";
  apply(page);
});

document.getElementById("cancel").addEventListener("click", () => {
  editing = null;
  document.getElementById("body").value = "";
  paintSave();
});

document.getElementById("export-all").addEventListener("click", exportAll);
document.getElementById("delete-all").addEventListener("click", removeAll);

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
  apply(await call("snapshot", {}));
}

async function call(name, args) {
  try {
    return JSON.parse(await invoke(name, args));
  } catch (_err) {
    return { ok: false, error: "io" };
  }
}

function apply(page) {
  if (page.strings) {
    strings = page.strings;
    paintChrome();
  }
  document.getElementById("path").textContent = page.path || "";
  if (!page.ok) {
    showError(page.error, "open");
    document.getElementById("items").replaceChildren();
    document.getElementById("empty").textContent = "";
    return;
  }
  clearError();
  document.getElementById("path").textContent = page.path || "";
  paintItems(page.items || []);
}

function paintChrome() {
  const title = text("window_title");
  document.title = title.en;
  pair("file-note", "file_not_encrypted");
  pair("delete-note", "delete_note");
  pair("warning-en", "warning", "en");
  pair("warning-ja", "warning", "ja");
  pair("items-heading", "items_heading");
  pair("tag-label", "tag_label");
  pair("text-label", "text_label");
  pair("cancel", "cancel_edit");
  fillSelect();
  paintSave();
  pair("export-all", "export_all");
  pair("delete-all", "delete_all");
  for (const [id, key] of buttons) {
    pair(id, key);
  }
}

function paintSave() {
  pair("save", editing === null ? "add_item" : "save_item");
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
  list.replaceChildren();
  if (items.length === 0) {
    pair("empty", "no_items");
    empty.hidden = false;
    return;
  }
  empty.hidden = true;
  empty.textContent = "";
  for (const item of items) {
    const block = document.createElement("div");
    block.className = "item";
    const tag = document.createElement("div");
    tag.textContent = line(item.tag === "work" ? "tag_work" : "tag_me");
    const body = document.createElement("div");
    body.textContent = item.body;
    const when = document.createElement("div");
    when.textContent = line("updated_label") + " " + new Date(item.updated_unix_ms).toISOString();
    const edit = document.createElement("button");
    edit.type = "button";
    edit.textContent = line("edit_item");
    edit.addEventListener("click", () => startEdit(item));
    const remove = document.createElement("button");
    remove.type = "button";
    remove.textContent = line("delete_item");
    remove.addEventListener("click", () => removeItem(item.id));
    block.append(tag, body, when, edit, remove);
    list.append(block);
  }
}

function startEdit(item) {
  editing = item.id;
  document.getElementById("tag").value = item.tag;
  document.getElementById("body").value = item.body;
  paintSave();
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
    document.getElementById("body").value = "";
  }
  apply(page);
}

async function exportAll() {
  const page = await call("export_all", {});
  if (!page.ok) {
    showError(page.error, "export");
    return;
  }
  document.getElementById("saved").textContent = line("saved_to") + "\n" + page.path;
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
  document.getElementById("pack").textContent = "";
  apply(page);
}

async function copyPack(kind) {
  const page = await call("make_pack", { kind });
  if (!page.ok) {
    showError(page.error, "pack");
    return;
  }
  document.getElementById("pack").textContent = page.pack;
  try {
    await navigator.clipboard.writeText(page.pack);
    clearError();
  } catch (_err) {
    showError("clipboard_failed", "copy");
  }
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
    document.getElementById("pack").textContent = made.pack;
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
  return "could_not_save";
}

function pair(id, key, only) {
  const node = document.getElementById(id);
  node.replaceChildren();
  const langs = only ? [only] : ["en", "ja"];
  langs.forEach((lang, index) => {
    if (index > 0) {
      node.append(document.createElement("br"));
    }
    const lineNode = document.createElement("span");
    lineNode.className = "pair";
    lineNode.textContent = text(key)[lang] || "";
    node.append(lineNode);
  });
}

function line(key) {
  const value = text(key);
  return value.en + "\n" + value.ja;
}

function text(key) {
  const en = strings && strings.en ? strings.en[key] : "";
  const ja = strings && strings.ja ? strings.ja[key] : "";
  return { en: en || "", ja: ja || "" };
}
