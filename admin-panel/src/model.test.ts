import { test, expect } from "bun:test";
import { postActions, state } from "./model";

test("只有可管理的普通草稿显示发布文章", () => {
  const author = { id: "alice", role: "author" };
  const admin = { id: "owner", role: "admin" };
  const draft = { author_id: "alice", published: null, blocked: 0, trashed: 0 };
  expect(postActions(draft, author)).toEqual(["publish_draft", "trash"]);
  expect(postActions(draft, admin)).toEqual(["publish_draft", "trash"]);
  expect(postActions(draft, { ...author, id: "bob" })).toEqual([]);
  expect(postActions({ ...draft, blocked: 1 }, author)).toEqual(["trash"]);
  expect(postActions({ ...draft, trashed: 1 }, admin)).toEqual([
    "restore",
    "purge",
  ]);
});

test("本人只能撤回，管理员只能下架他人的文章", () => {
  const admin = { id: "owner", role: "admin" };
  const author = { id: "alice", role: "author" };
  const post = { author_id: "alice", published: 1, blocked: 0, trashed: 0 };
  const own = { ...post, author_id: admin.id };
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
