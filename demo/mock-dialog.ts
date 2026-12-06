/** Bản demo: giả lập hộp thoại chọn thư mục của Windows. */
export async function open(): Promise<string> {
  await new Promise((r) => setTimeout(r, 300));
  return "D:\\Video\\Thang 12";
}
