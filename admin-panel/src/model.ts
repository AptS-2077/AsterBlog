import type { Draft } from "./Composer";
import type { User } from "./Login";
export type Post = {
  id: string;
  author_id: string;
  author: string;
  title: string;
  head: number;
  published: number | null;
  blocked: number;
  trashed: number;
  reason: string;
  generation: number;
  updated_at: string;
};
export type Version = Draft & {
  revision: number;
  saved_by: string;
  saved_at: string;
};
export type Detail = { post: Post; versions: Version[] };
export type Comment = {
  id: string;
  nickname: string;
  logged_in: boolean;
  message: string;
  ip: string;
  title: string;
  status: string;
  created_at: string;
  acted_by: string | null;
};
export const labels: Record<string, string> = {
  admin: "管理员",
  author: "作者",
  visitor: "访客",
  pending: "待审核",
  public: "已公开",
  hidden: "已隐藏",
  rejected: "已拒绝",
  posts: "文章管理",
  trash: "回收站",
  users: "用户管理",
  moderation: "评论审核",
  profile: "个人设置",
  all: "全部",
  save: "保存草稿",
  publish: "发布",
  publish_draft: "发布文章",
  withdraw: "撤回为草稿",
  block: "下架文章",
  unblock: "解除下架",
  remove: "移入回收站",
  restore: "恢复",
  purge: "永久删除",
};
export function postActions(
  post: Pick<Post, "author_id" | "published" | "blocked" | "trashed">,
  user: Pick<User, "id" | "role">,
) {
  const own = post.author_id === user.id;
  const admin = user.role === "admin";
  if (!admin && !(own && user.role === "author")) return [];
  if (post.trashed) return ["restore", "purge"];
  if (post.blocked) return admin ? ["unblock", "trash"] : ["trash"];
  if (post.published) return [own ? "withdraw" : "block", "trash"];
  return ["publish_draft", "trash"];
}
export const state = (p: Pick<Post, "trashed" | "blocked" | "published">) =>
  p.trashed ? "回收站" : p.blocked ? "已下架" : p.published ? "已发布" : "草稿";
export const date = (s: string) =>
  new Date(s).toLocaleString("zh-CN", {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
