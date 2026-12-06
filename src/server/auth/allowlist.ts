/** Danh sách email được đăng nhập (ADR-V1-02), từ ALLOWED_EMAILS, cách nhau dấu phẩy. */
export function parseAllowlist(raw: string): Set<string> {
  return new Set(
    raw
      .split(",")
      .map((e) => e.trim().toLowerCase())
      .filter((e) => e.length > 0),
  );
}

export function isAllowedEmail(email: string | null | undefined, allowlist: Set<string>): boolean {
  if (!email) return false;
  return allowlist.has(email.trim().toLowerCase());
}
