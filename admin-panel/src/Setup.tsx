import { useState, useRef } from "react";
import { Brand } from "./Login";
import { api, describe } from "./api";
import { ArrowRight, Check } from "./Icon";

window.addEventListener("pageshow", (event) => {
  if (event.persisted && location.pathname === "/setup") location.reload();
});
const stages = ["验证身份", "连接数据库", "创建站点"];
export function Setup() {
  const [step, next] = useState(0),
    [busy, setBusy] = useState(false),
    [error, report] = useState("");
  const [engine, choose] = useState("sqlite");
  const ticket = useRef("");
  const pending = useRef(false);
  return (
    <main className="mx-auto max-w-135 px-5 py-9 sm:py-16">
      <Brand />
      <ol className="steps">
        {stages.map((text, i) => (
          <li key={text} aria-current={step === i ? "step" : undefined}>
            <span>{step > i ? <Check /> : i + 1}</span>
            {text}
          </li>
        ))}
      </ol>
      <form
        className="panel grid gap-5 p-6 sm:p-9"
        onSubmit={async (e) => {
          e.preventDefault();
          if (pending.current) return;
          pending.current = true;
          setBusy(true);
          report("");
          const values = Object.fromEntries(
            new FormData(e.currentTarget),
          ) as Record<string, string>;
          try {
            if (step === 0) {
              const result = await api<{ ticket: string; configured: boolean }>(
                "setup",
                { action: "verify", code: values.code.trim() },
              );
              ticket.current = result.ticket;
              if (result.configured) choose("fixed");
            } else if (step === 1) {
              let database = engine;
              if (engine === "mysql" || engine === "postgres") {
                const url = new URL(
                  engine +
                    "://" +
                    values.host +
                    ":" +
                    values.port +
                    "/" +
                    encodeURIComponent(values.db),
                );
                url.username = values.user;
                url.password = values.password;
                database = url.toString();
              }
              await api("setup", {
                action: "database",
                code: ticket.current,
                database,
              });
            } else {
              if (values.password !== values.repeat)
                throw Error("两次输入的密码不一致");
              await api("setup", {
                action: "finish",
                code: ticket.current,
                name: values.name,
                title: values.title,
                password: values.password,
                email: values.email,
                registration: !!values.registration,
              });
              ticket.current = "";
            }
            next(step + 1);
          } catch (e) {
            report(describe(e));
          } finally {
            pending.current = false;
            setBusy(false);
          }
        }}
      >
        {step === 0 && (
          <>
            <div>
              <h1>欢迎使用 AsterBlog</h1>
              <p className="text-subtle mt-2">
                从启动服务的终端复制一次性安装码，验证你是这台服务器的管理者。
              </p>
            </div>
            <label>
              安装码
              <input
                name="code"
                required
                autoComplete="off"
                placeholder="粘贴 32 位安装码"
              />
            </label>
            <small>
              安装码 30 分钟内有效。离开向导或安装码失效后，请重启服务获取新码。
            </small>
          </>
        )}
        {step === 1 && (
          <>
            <h1>连接数据库</h1>
            {engine === "fixed" ? (
              <p>检测到已有数据库配置，将验证连接和安装状态。</p>
            ) : (
              <label>
                数据库类型
                <select value={engine} onChange={(e) => choose(e.target.value)}>
                  <option value="sqlite">SQLite</option>
                  <option value="mysql">MySQL</option>
                  <option value="postgres">PostgreSQL</option>
                </select>
              </label>
            )}
            {engine === "sqlite" && (
              <p className="text-subtle">
                适合单机使用。数据库文件将保存在
                data/aster.sqlite，无需另装服务。
              </p>
            )}
            {(engine === "mysql" || engine === "postgres") && (
              <div className="grid gap-3" key={engine}>
                <div className="grid grid-cols-[1fr_6rem] gap-3">
                  <label>
                    主机
                    <input name="host" required defaultValue="localhost" />
                  </label>
                  <label>
                    端口
                    <input
                      type="number"
                      name="port"
                      min="1"
                      max="65535"
                      required
                      defaultValue={engine === "mysql" ? 3306 : 5432}
                    />
                  </label>
                </div>
                <label>
                  数据库名
                  <input name="db" required />
                </label>
                <label>
                  数据库用户
                  <input name="user" required />
                </label>
                <label>
                  数据库密码
                  <input name="password" type="password" />
                </label>
                <small>
                  请使用已创建的空数据库。连接信息保存在服务器的 data/connection
                  文件中。
                </small>
              </div>
            )}
          </>
        )}
        {step === 2 && (
          <>
            <h1>创建你的站点</h1>
            <label>
              站点标题
              <input
                name="title"
                defaultValue="AsterBlog"
                required
                maxLength={120}
              />
            </label>
            <label>
              管理员用户名
              <input
                name="name"
                placeholder="3–32 位小写字母、数字、- 或 _"
                autoComplete="username"
                required
              />
            </label>
            <label>
              管理员密码
              <input
                name="password"
                type="password"
                autoComplete="new-password"
                minLength={12}
                placeholder="至少 12 个字符"
                required
              />
            </label>
            <label>
              确认密码
              <input
                name="repeat"
                type="password"
                autoComplete="new-password"
                required
              />
            </label>
            <label>
              头像邮箱（选填）
              <input type="email" name="email" placeholder="用于 Gravatar" />
            </label>
            <label className="switchline">
              <input type="checkbox" name="registration" defaultChecked />
              允许注册访客账号
            </label>
          </>
        )}
        {error && <p role="alert">{error}</p>}
        {step < 3 ? (
          <button className="primary" disabled={busy}>
            {busy
              ? "处理中…"
              : ["验证安装码", "测试连接并继续", "安装 AsterBlog"][step]}
            <ArrowRight />
          </button>
        ) : (
          <>
            <h1>站点已就绪</h1>
            <p>已创建首篇示例文章。安装入口现已关闭。</p>
            <a href="/admin/" className="text-primary">
              登录创作中心 <ArrowRight />
            </a>
            <a href="/">查看博客</a>
          </>
        )}
      </form>
    </main>
  );
}
