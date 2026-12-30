export async function api<T>(path: string, body?: unknown): Promise<T> {
  const response = await fetch(
    "/api/" + path,
    body === undefined
      ? {}
      : {
          method: "POST",
          headers: { "Content-Type": "application/json", "X-Aster": "1" },
          body: JSON.stringify(body),
        },
  );
  if (!response.ok) {
    const message = await response.text();
    throw new Error(
      message.length < 180 && message ? message : "操作失败，请稍后再试",
    );
  }
  return response.json();
}
export function describe(error: unknown) {
  return error instanceof Error ? error.message : "连接失败，请重试";
}
