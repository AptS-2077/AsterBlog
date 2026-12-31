import { test, expect } from "bun:test";
import { postActions, state } from "./model";

test("本人只能撤回，管理员只能下架他人的文章", () => {
  const admin = { name: "owner", role: "admin" };
  const author = { name: "alice", role: "author" };
  const post = { author: "alice", published: 1, blocked: 0, trashed: 0 };
  const own = { ...post, author: admin.name };
  expect(postActions(own, admin)).toEqual(["withdraw", "trash"]);
  expect(postActions(post, author)).toEqual(["withdraw", "trash"]);
  expect(postActions(post, admin)).toEqual(["block", "trash"]);
  expect(postActions(own, author)).toEqual([]);
  // 管理员仍可解除旧版本中对本人文章的下架限制。
  expect(postActions({ ...own, published: null, blocked: 1 }, admin)).toEqual([
    "unblock",
    "trash",
  ]);
});

test("下架标记在回收站内保留，恢复后仍受限制", () => {
  const post = { trashed: 1, blocked: 1, published: null };
  expect(state(post)).toBe("回收站");
  expect(state({ ...post, trashed: 0 })).toBe("已下架");
  expect(state({ ...post, trashed: 0, blocked: 0 })).toBe("草稿");
  expect(state({ trashed: 0, blocked: 0, published: 1 })).toBe("已发布");
});
