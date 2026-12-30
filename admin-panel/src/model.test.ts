import { test, expect } from "bun:test";
import { state } from "./model";
test("下架标记在回收站内保留，恢复后仍受限制", () => {
  const post = { trashed: 1, blocked: 1, published: null };
  expect(state(post)).toBe("回收站");
  expect(state({ ...post, trashed: 0 })).toBe("已下架");
  expect(state({ ...post, trashed: 0, blocked: 0 })).toBe("草稿");
  expect(state({ trashed: 0, blocked: 0, published: 1 })).toBe("已发布");
});
