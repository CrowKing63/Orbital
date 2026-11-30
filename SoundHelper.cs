using System;
using System.IO;
using System.Media;

namespace Orbital
{
    internal static class SoundHelper
    {
        public static void PlayPopupSound()
        {
            if (!SettingsManager.CurrentSettings.SoundEnabled) return;
            PlayAsync(frequency: 820, durationMs: 35, decayRate: 55, volume: 0.13);
        }

        public static void PlayActionSound()
        {
            if (!SettingsManager.CurrentSettings.SoundEnabled) return;
            PlayAsync(frequency: 1100, durationMs: 55, decayRate: 45, volume: 0.15);
        }

        private static void PlayAsync(double frequency, int durationMs, double decayRate, double volume)
        {
            try
            {
                byte[] wav = GenerateWav(frequency, durationMs, decayRate, volume);
                var ms = new MemoryStream(wav);
                var player = new SoundPlayer(ms);
                player.Play();
            }
            catch {  }
        }

        private static byte[] GenerateWav(double frequency, int durationMs, double decayRate, double volume)
        {
            const int sampleRate   = 44100;
            const int bitsPerSample = 16;
            const int channels     = 1;
            int sampleCount = sampleRate * durationMs / 1000;
            int dataSize    = sampleCount * (bitsPerSample / 8);

            using var ms = new MemoryStream(44 + dataSize);
            using var w  = new BinaryWriter(ms);

            w.Write((byte)'R'); w.Write((byte)'I'); w.Write((byte)'F'); w.Write((byte)'F');
            w.Write(36 + dataSize);
            w.Write((byte)'W'); w.Write((byte)'A'); w.Write((byte)'V'); w.Write((byte)'E');

            w.Write((byte)'f'); w.Write((byte)'m'); w.Write((byte)'t'); w.Write((byte)' ');
            w.Write(16);
            w.Write((short)1);
            w.Write((short)channels);
            w.Write(sampleRate);
            w.Write(sampleRate * channels * (bitsPerSample / 8));
            w.Write((short)(channels * (bitsPerSample / 8)));
            w.Write((short)bitsPerSample);

            w.Write((byte)'d'); w.Write((byte)'a'); w.Write((byte)'t'); w.Write((byte)'a');
            w.Write(dataSize);

            for (int i = 0; i < sampleCount; i++)
            {
                double t        = (double)i / sampleRate;
                double envelope = Math.Exp(-t * decayRate);
                double sample   = Math.Sin(2.0 * Math.PI * frequency * t) * envelope * volume;
                short  pcm      = (short)Math.Clamp(sample * short.MaxValue, short.MinValue, short.MaxValue);
                w.Write(pcm);
            }

            return ms.ToArray();
        }
    }
}
