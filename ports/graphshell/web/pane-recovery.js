export async function preserveEdits(record, host, download) {
  const data = new Blob([JSON.stringify(record)], { type: "application/json" });
  const suggestedName = "turnstone-unconfirmed-pane.json";
  if (!host.showSaveFilePicker) {
    download(data, suggestedName);
    return false;
  }
  const file = await host.showSaveFilePicker({ suggestedName });
  const stream = await file.createWritable();
  try {
    await stream.write(data);
    await stream.close();
  } catch (error) {
    await stream.abort().catch(() => {});
    throw error;
  }
  return true;
}
