/** Bản demo: giả lập hộp thoại chọn thư mục hoặc file của Windows. */
export async function open(options: { directory?: boolean; filters?: { extensions: string[] }[] } = {}): Promise<string> {
  await new Promise((r) => setTimeout(r, 300));
  const ext = options.filters?.[0]?.extensions[0];
  if (!options.directory && ext === "xlsx") return "D:\\Video\\caption-thang-12.xlsx";
  if (!options.directory && ext === "zip") return "C:\\Users\\ban\\Downloads\\Content-Publisher_0.0.3_cap-nhat.zip";
  return "D:\\Video\\Thang 12";
}
