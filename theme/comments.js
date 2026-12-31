(async () => {
  const root = document.querySelector("#comments");
  const form = root.querySelector("form");
  const button = form.querySelector("button");
  const status = form.querySelector("[role=status]");
  const url = "/api/comments/" + root.dataset.post;
  async function load() {
    const response = await fetch(url);
    if (!response.ok) throw Error("评论暂时不可用");
    const rows = await response.json();
    const entries = root.querySelector("#entries");
    entries.replaceChildren();
    for (const c of rows) {
      const item = document.createElement("article");
      const img = document.createElement("img");
      img.alt = "";
      img.loading = "lazy";
      img.src = "/api/avatar/" + c.id;
      const name = document.createElement(c.website ? "a" : "strong");
      name.textContent = c.nickname;
      if (c.website) {
        name.href = c.website;
        name.rel = "nofollow ugc noreferrer";
      }
      const meta = document.createElement("small");
      meta.textContent =
        "　" +
        (c.logged_in ? "已登录" : "未登录") +
        " · " +
        new Date(c.created_at).toLocaleString();
      const body = document.createElement("p");
      body.textContent = c.message;
      item.append(img, name, meta, body);
      entries.append(item);
    }
  }
  try {
    await load();
    const res = await fetch("/api/me");
    if (!res.ok && res.status !== 401) return;
    const anonymous = !res.ok;
    if (!anonymous) form.querySelector("fieldset").remove();
    form.querySelector("#identity").textContent = anonymous
      ? "未登录，评论审核通过后可见。"
      : "当前账号 · " + (await res.json()).nickname;
    root.hidden = false;
    form.onsubmit = async (e) => {
      e.preventDefault();
      if (button.disabled) return;
      button.disabled = true;
      try {
        const data = Object.fromEntries(new FormData(form));
        const response = await fetch(url, {
          method: "POST",
          headers: { "Content-Type": "application/json", "X-Aster": "1" },
          body: JSON.stringify({ ...data, anonymous }),
        });
        if (!response.ok) throw Error(await response.text());
        form.reset();
        status.textContent =
          (await response.json()) === "pending"
            ? "评论已提交，等待审核。"
            : "评论已发表。";
        await load();
      } catch (error) {
        status.textContent = error.message;
      } finally {
        button.disabled = false;
      }
    };
  } catch {
    root.hidden = false;
    form.hidden = true;
    root.querySelector("#entries").textContent = "评论暂时不可用。";
  }
})();
