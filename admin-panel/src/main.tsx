import { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { Dialog } from "@base-ui/react/dialog";
import { Menu } from "@base-ui/react/menu";
import { Login, Brand, type User } from "./Login";
import { Setup } from "./Setup";
import { Composer, type Draft } from "./Composer";
import { api, describe } from "./api";
import {
  type Post,
  type Detail,
  type Comment,
  date,
  postActions,
  state,
  labels,
} from "./model";
import {
  Files,
  Trash,
  Users,
  Inbox,
  Plus,
  History,
  Back,
  More,
  Logout,
  External,
  File,
  Search,
  Sun,
  Down,
  Sidebar,
} from "./Icon";
import "./style.css";

const blank: Draft = { title: "", content: "" };
function applyTheme(value: string) {
  localStorage.setItem("theme", value);
  document.documentElement.classList.toggle(
    "dark",
    value === "dark" ||
      (value === "system" && matchMedia("(prefers-color-scheme:dark)").matches),
  );
}
const theme = () => localStorage.getItem("theme") || "light";
applyTheme(theme());
matchMedia("(prefers-color-scheme:dark)").addEventListener("change", () =>
  applyTheme(theme()),
);

function App() {
  const [user, setUser] = useState<User | null>();
  useEffect(() => {
    api<User>("me")
      .then(setUser)
      .catch(() => setUser(null));
  }, []);
  if (user === undefined) return <div className="loading" />;
  return user ? (
    <Studio user={user} setUser={setUser} exit={() => setUser(null)} />
  ) : (
    <Login enter={setUser} />
  );
}

function Studio({
  user,
  setUser,
  exit,
}: {
  user: User;
  setUser: (user: User) => void;
  exit: () => void;
}) {
  const admin = user.role === "admin",
    writer = admin || user.role === "author";
  const [page, select] = useState(writer ? "posts" : "profile");
  const [posts, setPosts] = useState<Post[]>([]);
  const [comments, setComments] = useState<Comment[]>([]);
  const [users, setUsers] = useState<User[]>([]);
  const [registration, allow] = useState(false);
  const [query, search] = useState(""),
    [filter, filterBy] = useState("全部");
  const [busy, wait] = useState(false),
    pending = useRef(false);
  const [error, report] = useState(""),
    [notice, say] = useState("");
  const [collapsed, toggle] = useState(false);
  const [confirm, ask] = useState<{
    title: string;
    body: string;
    reason?: boolean;
    run: (reason: string) => Promise<void>;
  } | null>(null);
  const [detail, show] = useState<Detail | null>(null);
  const [draft, change] = useState<Draft>(blank);
  const [history, reveal] = useState(false);
  const [editing, edit] = useState(false);
  const base = detail?.versions[0] || blank;
  const dirty =
    editing && (draft.title !== base.title || draft.content !== base.content);
  useEffect(() => {
    if (!dirty) return;
    const warn = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = true;
    };
    addEventListener("beforeunload", warn);
    return () => removeEventListener("beforeunload", warn);
  }, [dirty]);
  useEffect(() => {
    if (!notice) return;
    const t = setTimeout(() => say(""), 3500);
    return () => clearTimeout(t);
  }, [notice]);
  async function run(action: () => Promise<void>) {
    if (pending.current) return;
    pending.current = true;
    wait(true);
    report("");
    say("");
    try {
      await action();
    } catch (e) {
      report(describe(e));
    } finally {
      pending.current = false;
      wait(false);
    }
  }
  async function load(section: string) {
    if (section === "posts" || section === "trash")
      setPosts(await api<Post[]>("posts"));
    if (section === "users") {
      setUsers(await api<User[]>("users"));
      allow(await api<boolean>("registration"));
    }
    if (section === "moderation")
      setComments(await api<Comment[]>("moderation"));
  }
  useEffect(() => {
    void run(() => load(page));
  }, []);
  function leave(fn: () => Promise<void>) {
    if (dirty)
      ask({ title: "放弃本次修改？", body: "尚未提交的文字将丢失。", run: fn });
    else void run(fn);
  }
  function go(section: string) {
    leave(async () => {
      edit(false);
      select(section);
      search("");
      filterBy("全部");
      await load(section);
    });
  }
  async function openPost(id?: string) {
    const data = id ? await api<Detail>("posts/" + id) : null;
    show(data);
    change(data?.versions[0] || blank);
    reveal(false);
    edit(true);
  }
  async function save(action: string) {
    const key = await api<string>("posts", {
      action,
      id: p?.id,
      generation: p?.generation,
      title: draft.title,
      content: draft.content,
    });
    if (action === "publish") {
      edit(false);
      select("posts");
      filterBy("全部");
      search("");
      await load("posts");
      say("文章已发布");
    } else {
      await openPost(key);
      say("已保存");
    }
  }
  function command(post: Post, action: string) {
    const title = action === "trash" ? "移入回收站" : labels[action];
    const subtitle: Record<string, string> = {
      publish_draft: "将按当前保存的内容发布，所有访客都能阅读。",
      purge: "文章、全部修订和评论将被永久删除，无法恢复。",
      block: "文章将立即停止公开。只有管理员可以解除限制。",
      withdraw: "文章将停止公开，可编辑后重新发布。",
      restore: post.blocked ? "恢复后仍为已下架。" : "恢复为草稿，需重新发布。",
      unblock: "解除限制后回到草稿。",
      trash: "文章将停止公开，保留修订和评论。",
    };
    ask({
      title,
      body: "《" + post.title + "》" + subtitle[action],
      reason: action === "block",
      run: async (reason) => {
        await api("posts", {
          action,
          id: post.id,
          generation: post.generation,
          reason,
        });
        await load(page);
        say(action === "publish_draft" ? "文章已发布" : "操作成功");
      },
    });
  }
  const nav = [
    ...(writer
      ? [
          { key: "posts", Icon: Files },
          { key: "moderation", Icon: Inbox },
          { key: "trash", Icon: Trash },
        ]
      : []),
    ...(admin ? [{ key: "users", Icon: Users }] : []),
    { key: "profile", Icon: Sun },
  ];
  const p = detail?.post;
  const trash = page === "trash";
  const results = posts.filter(
    (x) =>
      !!x.trashed === trash &&
      (filter === "全部" || state(x) === filter) &&
      (x.title + " " + x.author).toLowerCase().includes(query.toLowerCase()),
  );
  const visible = comments.filter(
    (x) => filter === "全部" || labels[x.status] === filter,
  );
  function tabs(values: string[]) {
    return (
      <div className="filters">
        {values.map((value) => (
          <button
            key={value}
            aria-pressed={value === filter}
            onClick={() => filterBy(value)}
          >
            {value}
          </button>
        ))}
      </div>
    );
  }
  function review(c: Comment, to: string) {
    void run(async () => {
      await api("moderation", { id: c.id, from: c.status, to });
      await load(page);
    });
  }
  return (
    <div className={"shell " + (collapsed ? "fold" : "")}>
      <aside>
        <Brand />
        <nav>
          {nav.map(({ key, Icon }) => (
            <button
              key={key}
              className={page === key ? "active" : ""}
              onClick={() => go(key)}
              disabled={busy}
            >
              <Icon />
              {labels[key]}
            </button>
          ))}
        </nav>
        <a href="/" target="_blank" rel="noreferrer">
          <External />
          查看博客
        </a>
      </aside>
      <div className="workspace">
        <header className="topbar">
          <button
            className="icon"
            aria-label="切换侧栏"
            onClick={() => toggle(!collapsed)}
          >
            <Sidebar />
          </button>
          <span>创作中心</span>
          <span className="text-subtle">/</span>
          {labels[page]}
          <Menu.Root>
            <Menu.Trigger className="plain right">
              <span className="avatar shrink-0">
                {Array.from(user.nickname)[0]?.toUpperCase()}
              </span>
              <span className="max-w-[22vw] truncate">{user.nickname}</span>
              <Down />
            </Menu.Trigger>
            <Menu.Portal>
              <Menu.Positioner sideOffset={6} align="end">
                <Menu.Popup className="popup">
                  <small>{labels[user.role]}</small>
                  <Menu.Item onClick={() => go("profile")}>个人设置</Menu.Item>
                  <Menu.Item
                    onClick={() =>
                      leave(async () => {
                        await api("logout", {});
                        exit();
                      })
                    }
                  >
                    <Logout />
                    退出登录
                  </Menu.Item>
                </Menu.Popup>
              </Menu.Positioner>
            </Menu.Portal>
          </Menu.Root>
        </header>
        <main className="work">
          {error && (
            <div role="alert" className="mb-4">
              {error}{" "}
              {error.includes("重新登录") && <a href="/admin/">重新登录</a>}
            </div>
          )}
          {notice && (
            <div role="status" className="notice">
              {notice}
            </div>
          )}
          {busy && <div className="loading" />}
          {editing ? (
            <div className="mx-auto max-w-250">
              <div className="tools">
                <button
                  className="plain"
                  disabled={busy}
                  onClick={() => go("posts")}
                >
                  <Back />
                  返回
                </button>
                <h2>{p ? state(p) : "写文章"}</h2>
                <div className="right flex gap-2 flex-wrap">
                  {p && (
                    <button
                      className="plain"
                      disabled={busy}
                      onClick={() => reveal(!history)}
                    >
                      <History />
                      修订记录
                    </button>
                  )}
                  {!p?.published && (
                    <button
                      disabled={busy || !dirty}
                      onClick={() => run(() => save("save"))}
                    >
                      保存草稿
                    </button>
                  )}
                  {!p?.blocked && (
                    <button
                      className="primary"
                      disabled={busy || (!!p?.published && !dirty)}
                      onClick={() => run(() => save("publish"))}
                    >
                      {p?.published ? "修改并发布" : "发布"}
                    </button>
                  )}
                </div>
              </div>
              {p?.reason && (
                <p role="alert" className="mb-4">
                  下架原因　{p.reason}
                </p>
              )}
              {history && detail && (
                <div className="panel mb-4 p-4">
                  <small>
                    选中修订可载入编辑器，确认发布前不会影响公开内容。
                  </small>
                  {detail.versions.map((v) => (
                    <div className="line" key={v.revision}>
                      <b>V{v.revision}</b>
                      <span className="grow truncate">{v.title}</span>
                      <small>
                        {v.saved_by} · {date(v.saved_at)}
                      </small>
                      <button
                        onClick={() =>
                          leave(async () => {
                            change(v);
                            reveal(false);
                          })
                        }
                      >
                        载入
                      </button>
                    </div>
                  ))}
                </div>
              )}
              <Composer draft={draft} change={change} disabled={busy} />
            </div>
          ) : (
            <>
              <div className="tools">
                <h1>{labels[page]}</h1>
                {page === "posts" && (
                  <button
                    className="primary right"
                    disabled={busy}
                    onClick={() => run(() => openPost())}
                  >
                    <Plus />
                    写文章
                  </button>
                )}
              </div>
              {(page === "posts" || trash) && (
                <>
                  <div className="tools">
                    {!trash && tabs(["全部", "已发布", "草稿", "已下架"])}
                    <label className="search">
                      <Search />
                      <input
                        type="search"
                        aria-label="搜索文章"
                        placeholder="搜索标题或作者"
                        value={query}
                        onChange={(e) => search(e.target.value)}
                      />
                    </label>
                  </div>
                  <div className="panel">
                    <div className="postrow heading">
                      <span>文章标题</span>
                      <span>作者</span>
                      <span>状态</span>
                      <span>最后更新</span>
                    </div>
                    {results.map((post) => (
                      <div className="postrow" key={post.id}>
                        {trash ? (
                          <strong className="truncate">{post.title}</strong>
                        ) : (
                          <button
                            className="postname"
                            disabled={busy}
                            onClick={() => run(() => openPost(post.id))}
                          >
                            <File />
                            <span className="truncate">{post.title}</span>
                          </button>
                        )}
                        <span className="truncate">{post.author}</span>
                        <span>
                          <span
                            className={
                              "badge " + (post.published ? "live" : "")
                            }
                          >
                            {state(post)}
                          </span>
                        </span>
                        <small>{date(post.updated_at)}</small>
                        <Menu.Root>
                          <Menu.Trigger
                            className="icon"
                            disabled={busy}
                            aria-label={post.title + " 更多"}
                          >
                            <More />
                          </Menu.Trigger>
                          <Menu.Portal>
                            <Menu.Positioner align="end" sideOffset={4}>
                              <Menu.Popup className="popup">
                                {!trash && (
                                  <Menu.Item
                                    onClick={() => run(() => openPost(post.id))}
                                  >
                                    编辑文章
                                  </Menu.Item>
                                )}
                                {post.published && (
                                  <Menu.Item
                                    render={
                                      <a
                                        href={"/posts/" + post.id + "/"}
                                        target="_blank"
                                        rel="noreferrer"
                                      />
                                    }
                                  >
                                    查看文章 <External />
                                  </Menu.Item>
                                )}
                                {postActions(post, user).map((action) => (
                                  <Menu.Item
                                    key={action}
                                    className={
                                      ["purge", "block", "trash"].includes(
                                        action,
                                      )
                                        ? "danger"
                                        : ""
                                    }
                                    onClick={() => command(post, action)}
                                  >
                                    {action === "trash"
                                      ? labels.remove
                                      : labels[action]}
                                  </Menu.Item>
                                ))}
                              </Menu.Popup>
                            </Menu.Positioner>
                          </Menu.Portal>
                        </Menu.Root>
                      </div>
                    ))}
                    {!results.length && !busy && (
                      <div className="empty">
                        {trash ? "回收站中没有匹配的文章" : "没有匹配的文章"}
                      </div>
                    )}
                  </div>
                </>
              )}
              {page === "moderation" && (
                <>
                  {tabs(["全部", "待审核", "已公开", "已隐藏", "已拒绝"])}
                  <div className="panel mt-4">
                    {visible.map((c) => (
                      <div className="line" key={c.id}>
                        <div className="grow min-w-0 wrap-anywhere">
                          <div className="flex items-center gap-2">
                            <img
                              className="avatar shrink-0 object-cover"
                              src={`/api/moderation/${c.id}/avatar`}
                              alt=""
                              loading="lazy"
                            />
                            <div className="min-w-0">
                              <b className="me-2">{c.nickname}</b>
                              <small>
                                <span className="whitespace-nowrap">
                                  {c.logged_in ? "已登录" : "未登录"}
                                </span>{" "}
                                · {date(c.created_at)} · {c.title}
                              </small>
                            </div>
                          </div>
                          <p className="my-2 whitespace-pre-wrap">
                            {c.message}
                          </p>
                          <small>
                            IP　{c.ip}　{c.acted_by && "处理人 " + c.acted_by}
                          </small>
                        </div>
                        <span className="badge">{labels[c.status]}</span>
                        {c.status === "pending" && (
                          <>
                            <button
                              disabled={busy}
                              onClick={() => review(c, "rejected")}
                            >
                              拒绝
                            </button>
                            <button
                              disabled={busy}
                              className="primary"
                              onClick={() => review(c, "public")}
                            >
                              通过
                            </button>
                          </>
                        )}
                        {c.status === "public" && (
                          <button
                            disabled={busy}
                            onClick={() => review(c, "hidden")}
                          >
                            隐藏
                          </button>
                        )}
                        {c.status === "hidden" && (
                          <button
                            disabled={busy}
                            onClick={() => review(c, "public")}
                          >
                            恢复
                          </button>
                        )}
                      </div>
                    ))}
                    {!visible.length && !busy && (
                      <div className="empty">暂无评论</div>
                    )}
                  </div>
                </>
              )}
              {page === "users" && (
                <div className="panel">
                  <div className="line">
                    <b className="grow">公开注册</b>
                    <button
                      disabled={busy}
                      onClick={() =>
                        run(async () =>
                          allow(
                            await api<boolean>("registration", !registration),
                          ),
                        )
                      }
                    >
                      {registration ? "关闭注册" : "开放注册"}
                    </button>
                  </div>
                  {users.map((u) => (
                    <div className="line" key={u.id}>
                      <div className="grow min-w-0 wrap-anywhere">
                        <strong>{u.nickname}</strong>{" "}
                        <small className="ms-2">@{u.username}</small>
                      </div>
                      <span className="badge">
                        {u.disabled ? "已停用" : labels[u.role]}
                      </span>
                      {u.role !== "admin" &&
                        [
                          u.role === "author" ? "降为访客" : "设为作者",
                          u.disabled ? "启用" : "停用",
                        ].map((action, i) => (
                          <button
                            key={action}
                            disabled={busy}
                            onClick={() =>
                              ask({
                                title: action,
                                body: `${u.nickname}（@${u.username}）的现有登录会话将失效。`,
                                run: async () => {
                                  await api("users", {
                                    id: u.id,
                                    role: i
                                      ? u.role
                                      : u.role === "author"
                                        ? "visitor"
                                        : "author",
                                    disabled: i ? !u.disabled : !!u.disabled,
                                  });
                                  await load("users");
                                },
                              })
                            }
                          >
                            {action}
                          </button>
                        ))}
                    </div>
                  ))}
                </div>
              )}
              {page === "profile" && (
                <div className="panel p-7 grid gap-5 max-w-160">
                  <h2 className="flex items-baseline gap-2">
                    <span className="wrap-anywhere">@{user.username}</span>
                    <small className="shrink-0">{labels[user.role]}</small>
                  </h2>
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      const value = String(
                        new FormData(e.currentTarget).get("nickname") ?? "",
                      );
                      void run(async () => {
                        const updated = await api<User>(
                          "profile/nickname",
                          value,
                        );
                        setUser(updated);
                        say("昵称已更新");
                      });
                    }}
                  >
                    <label>
                      公开昵称
                      <input
                        key={user.nickname}
                        name="nickname"
                        defaultValue={user.nickname}
                        required
                        autoComplete="nickname"
                        aria-describedby="nickname-note"
                      />
                    </label>
                    <small id="nickname-note" className="mt-2 block">
                      1–64
                      个字符。修改后，已发布文章和历史评论会同步显示新昵称。登录用户名保持不变。
                    </small>
                    <button className="primary mt-4" disabled={busy}>
                      保存昵称
                    </button>
                  </form>
                  <label>
                    外观
                    <select
                      defaultValue={theme()}
                      onChange={(e) => applyTheme(e.target.value)}
                    >
                      <option value="light">浅色</option>
                      <option value="dark">深色</option>
                      <option value="system">跟随系统</option>
                    </select>
                  </label>
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      const email = new FormData(e.currentTarget).get("email");
                      void run(async () => {
                        await api("profile", email);
                        say("头像设置已保存");
                      });
                    }}
                  >
                    <label>
                      Gravatar 头像邮箱
                      <input
                        type="email"
                        name="email"
                        placeholder="填写新邮箱，留空可清除头像"
                      />
                    </label>
                    <button className="primary mt-4" disabled={busy}>
                      更新头像
                    </button>
                  </form>
                  <a href="/" className="text-primary">
                    前往博客 <External />
                  </a>
                </div>
              )}
            </>
          )}
        </main>
      </div>
      <Dialog.Root
        open={!!confirm}
        onOpenChange={(v) => {
          if (!v) ask(null);
        }}
      >
        <Dialog.Portal>
          <Dialog.Backdrop className="shade" />
          <Dialog.Popup className="dialog">
            <Dialog.Title>{confirm?.title}</Dialog.Title>
            <Dialog.Description>{confirm?.body}</Dialog.Description>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const v = String(
                  new FormData(e.currentTarget).get("reason") || "",
                );
                if (confirm) {
                  ask(null);
                  void run(() => confirm.run(v));
                }
              }}
            >
              {confirm?.reason && (
                <textarea
                  name="reason"
                  aria-label="下架原因"
                  placeholder="下架原因"
                  required
                  maxLength={512}
                />
              )}
              <div className="flex justify-end gap-3 mt-6">
                <Dialog.Close>取消</Dialog.Close>
                <button disabled={busy} className="primary">
                  确认
                </button>
              </div>
            </form>
          </Dialog.Popup>
        </Dialog.Portal>
      </Dialog.Root>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(
  location.pathname === "/setup" ? <Setup /> : <App />,
);
