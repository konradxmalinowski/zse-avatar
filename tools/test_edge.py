"""Edge TTS latency test for Polish neural voices (time to first audio chunk and total)."""
import asyncio, time
import edge_tts
from pathlib import Path

OUT = Path("/mnt/c/Users/malin/OneDrive/Desktop/zse-avatar/probki_glosow")
OUT.mkdir(parents=True, exist_ok=True)
TEXTS = ["Cześć! Jestem Konrad, wirtualny ambasador Zespołu Szkół Elektronicznych w Zduńskiej Woli.",
         "W technikum możesz wybrać zawód technika informatyka, programisty, elektronika, automatyka, elektryka lub robotyka.",
         "Podania można było składać od dwudziestego siódmego kwietnia do dwudziestego pierwszego maja."]

async def one(voice, text, path, rate):
    t = time.perf_counter(); first = None; data = b""
    async for ch in edge_tts.Communicate(text, voice, rate=rate).stream():
        if ch["type"] == "audio":
            if first is None:
                first = time.perf_counter() - t
            data += ch["data"]
    path.write_bytes(data)
    return first, time.perf_counter() - t

async def main():
    for voice in ["pl-PL-MarekNeural", "pl-PL-ZofiaNeural"]:
        for i, text in enumerate(TEXTS):
            f, tot = await one(voice, text, OUT / f"edge_{voice.split('-')[2]}_{i+1}.mp3", "+0%")
            print(f"{voice} #{i+1}: first chunk {f*1000:.0f} ms, total {tot*1000:.0f} ms")

asyncio.run(main())
