// Reads a picked file away from the thread that draws: a file can be tens of megabytes.
onmessage = ({ data }: MessageEvent<File>) => {
  const reader = new FileReader();
  reader.onload = () => {
    const url = reader.result as string;
    const comma = url.indexOf(',');
    // An empty file gives a URL with nothing after its type.
    postMessage(comma < 0 ? '' : url.slice(comma + 1));
  };
  reader.onerror = () => postMessage(null);
  reader.readAsDataURL(data);
};
