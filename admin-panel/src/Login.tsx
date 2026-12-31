import { useState, useRef, useEffect } from "react";
import { ArrowRight, BrandIcon, External } from "./Icon";
import { api, describe } from "./api";
export type User = {
  id: string;
  username: string;
  nickname: string;
  role: string;
  disabled: number;
};
export function Brand() {
  return (
    <strong className="brand">
      <BrandIcon />
      AsterBlog
    </strong>
  );
}
export function Login({ enter }: { enter: (u: User) => void }) {
  const [register, setRegister] = useState(false);
  const [enabled, allow] = useState(false);
  useEffect(() => {
    api<boolean>("registration")
      .then(allow)
      .catch(() => allow(false));
  }, []);
  const [busy, setBusy] = useState(false);
  const pending = useRef(false);
  const [message, setMessage] = useState("");
  return (
    <main className="min-h-dvh grid grid-rows-[auto_1fr_auto] px-5">
      <header className="flex items-center justify-between py-6 sm:px-6">
        <Brand />
        <a href="/">
          公开博客 <External />
        </a>
      </header>
      <div className="grid place-items-center">
        <form
          className="bg-card w-full max-w-100 rounded-2xl p-7 sm:p-10 grid gap-5"
          onSubmit={async (e) => {
            e.preventDefault();
            if (pending.current) return;
            pending.current = true;
            const data = Object.fromEntries(new FormData(e.currentTarget));
            setBusy(true);
            setMessage("");
            try {
              enter(await api<User>(register ? "register" : "login", data));
            } catch (error) {
              setMessage(describe(error));
            } finally {
              setBusy(false);
              pending.current = false;
            }
          }}
        >
          <div>
            <h1>{register ? "创建账号" : "登录创作中心"}</h1>
            <p className="text-subtle mt-1.5">
              {register
                ? "注册后可发表评论，管理员可授予作者权限。"
                : "使用你的 AsterBlog 账号继续。"}
            </p>
          </div>
          <label>
            用户名
            <input
              name="name"
              required
              autoComplete="username"
              placeholder={
                register ? "3–32 位小写字母、数字、- 或 _" : "输入用户名"
              }
            />
          </label>
          <label>
            密码
            <input
              name="password"
              required
              type="password"
              autoComplete={register ? "new-password" : "current-password"}
              placeholder={register ? "至少 12 个字符" : "输入密码"}
            />
          </label>
          {message && <p role="alert">{message}</p>}
          <button disabled={busy} className="primary mt-1">
            {busy ? "请稍候…" : register ? "注册并进入" : "登录"} <ArrowRight />
          </button>
          {enabled && (
            <button
              className="plain"
              type="button"
              disabled={busy}
              onClick={() => {
                setRegister(!register);
                setMessage("");
              }}
            >
              {register ? "已有账号，去登录" : "注册新账号"}
            </button>
          )}
        </form>
      </div>
      <footer className="py-7 text-center text-subtle text-xs">
        AsterBlog
      </footer>
    </main>
  );
}
