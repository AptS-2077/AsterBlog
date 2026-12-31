import { test, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { resolve, join } from "node:path";
import { tmpdir } from "node:os";
import { createInterface } from "node:readline";

test("首次安装、锁定向导、发布、匿名评论与审核", async ({ page, browser }) => {
  const dir = mkdtempSync(join(tmpdir(), "ab-test-"));
  const server = spawn(resolve("../target/debug/aster_blog"), [], {
    cwd: dir,
    env: { AB_BIND: "127.0.0.1:43197" },
  });
  const root = "http://127.0.0.1:43197";
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (msg) => {
    if (
      msg.type() === "error" &&
      !msg.text().includes("Failed to load resource")
    )
      errors.push(msg.text());
  });
  server.stderr.on("data", (b) => console.log(b.toString()));
  const click = async (name: string) =>
    page.getByRole("button", { name, exact: true }).click();
  const check = async (name: string) => {
    for (const width of [375, 768, 1024, 1440]) {
      await page.setViewportSize({ width, height: 850 });
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth),
      ).toBeLessThanOrEqual(width);
      if (process.env.AB_SHOTS && [375, 1440].includes(width))
        await page.screenshot({
          path: join(process.env.AB_SHOTS, name + width + ".png"),
        });
    }
  };
  try {
    let code = "";
    for await (const line of createInterface({ input: server.stdout })) {
      if (line.includes("一次性安装码")) code = line.split(" ").pop()!;
      if (line.includes("listening")) break;
    }
    expect(code.length).toBe(32);
    await page.goto(root);
    await page.getByRole("heading", { name: "欢迎使用 AsterBlog" }).waitFor();
    await check("setup");
    await page.getByLabel("安装码").fill(code);
    await click("验证安装码");
    await click("测试连接并继续");
    await page.getByLabel("管理员用户名").fill("writer");
    await page.getByLabel("管理员密码").fill("browser-test-password");
    await page.getByLabel("确认密码").fill("browser-test-password");
    await click("安装 AsterBlog");
    await expect(page.getByText("站点已就绪")).toBeVisible({ timeout: 15000 });
    await page.getByText("登录创作中心").click();
    await page.goBack();
    await expect(page.getByLabel("安装码")).toHaveCount(0);
    expect((await page.goto(root + "/setup"))?.status()).toBe(404);
    expect((await page.reload())?.status()).toBe(404);
    await page.goto(root + "/admin/");
    await page.getByLabel("用户名").fill("writer");
    await page.getByLabel("密码").fill("browser-test-password");
    await click("登录");
    await page.getByText("你好，世界！", { exact: true }).waitFor();
    await check("studio");
    await click("写文章");
    await page.getByLabel("文章标题").fill("第一篇笔记");
    await page.getByLabel("文章正文").fill("## 你好\n\n**AsterBlog**");
    await click("预览");
    await expect(page.locator(".reading strong")).toContainText("AsterBlog");
    await click("编辑");
    await check("editor");
    await click("发布");
    await page.getByText("第一篇笔记", { exact: true }).waitFor();
    const reader = await browser.newPage();
    await reader.goto(root);
    await reader.getByText("第一篇笔记").click();
    await reader.getByLabel("昵称").fill("访客");
    await reader.getByLabel("评论内容").fill("阅读愉快");
    await reader.getByText("发表评论").click();
    await expect(reader.getByRole("status")).toContainText("等待审核");
    await click("评论审核");
    await expect(page.getByText(/127.0.0.1/)).toBeVisible();
    const avatars = page.locator('img[src^="/api/moderation/"]');
    await expect(avatars).toHaveCount(1);
    await expect
      .poll(() => avatars.evaluate((img: HTMLImageElement) => img.naturalWidth))
      .toBeGreaterThan(0);
    await expect(page.getByText("访客", { exact: true })).toHaveCSS(
      "margin-inline-end",
      "8px",
    );
    await click("通过");
    await expect(page.locator(".badge")).toContainText("已公开");
    await reader.reload();
    await expect(reader.locator("#entries")).toContainText("阅读愉快");
    const postId = new URL(reader.url()).pathname.split("/")[2];
    const reply = await page.request.post(root + "/api/comments/" + postId, {
      headers: { "X-Aster": "1" },
      data: { message: "谢谢！" },
    });
    expect(reply.ok()).toBeTruthy();
    await click("文章管理");
    await click("评论审核");
    await expect(avatars).toHaveCount(2);
    await expect(page.getByText("已登录", { exact: true })).toBeVisible();
    await expect(page.getByText("未登录", { exact: true })).toBeVisible();
    await expect
      .poll(() =>
        avatars.evaluateAll((images) =>
          images.every((img) => (img as HTMLImageElement).naturalWidth > 0),
        ),
      )
      .toBe(true);
    await check("moderation");
    await click("个人设置");
    const nickname = page.getByLabel("公开昵称");
    await expect(nickname).toHaveValue("writer");
    await nickname.fill("星河旅人");
    await click("保存昵称");
    await expect(page.getByText("昵称已更新")).toBeVisible();
    await expect(page.locator(".topbar")).toContainText("星河旅人");
    await check("profile");
    await reader.reload();
    await expect(reader.locator("article .date")).toContainText("星河旅人");
    await expect(reader.locator("#entries")).toContainText("星河旅人");
    await expect(reader.locator("#entries")).toContainText("访客");
    await expect(reader.locator("body")).not.toContainText("writer");
    await click("用户管理");
    const account = page.locator(".line").filter({ hasText: "@writer" });
    await expect(account).toContainText("星河旅人");
    await reader.close();
    await click("文章管理");
    await click("第一篇笔记 更多");
    await expect(page.getByRole("menuitem", { name: /下架/ })).toHaveCount(0);
    await page.getByRole("menuitem", { name: "撤回为草稿" }).click();
    await click("确认");
    await expect(page.getByText("操作成功")).toBeVisible();
    await click("第一篇笔记 更多");
    await page.getByRole("menuitem", { name: "移入回收站" }).click();
    await click("确认");
    await expect(page.getByText("第一篇笔记", { exact: true })).toHaveCount(0);
    await click("回收站");
    await click("第一篇笔记 更多");
    await page.getByRole("menuitem", { name: "恢复" }).click();
    await click("确认");
    await expect(page.getByText("第一篇笔记", { exact: true })).toHaveCount(0);
    await click("文章管理");
    await expect(page.getByText("草稿", { exact: true }).last()).toBeVisible();
    await page.setViewportSize({ width: 375, height: 850 });
    await click("第一篇笔记 更多");
    await expect(page.getByRole("menuitem")).toHaveText([
      "编辑文章",
      "发布文章",
      "移入回收站",
    ]);
    await page.getByRole("menuitem", { name: "发布文章" }).click();
    await click("确认");
    await expect(page.getByText("文章已发布")).toBeVisible();
    await expect((await page.request.get(root)).text()).resolves.toContain(
      "第一篇笔记",
    );
    await page.setViewportSize({ width: 1440, height: 850 });
    await click("用户管理");
    await click("关闭注册");
    await expect(page.getByRole("button", { name: "开放注册" })).toBeVisible();
    expect(errors).toEqual([]);
  } finally {
    server.kill();
    rmSync(dir, { recursive: true, force: true });
  }
});
