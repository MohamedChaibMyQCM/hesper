// Does a running encoder obey a new bitrate, and how fast?
//
// Opens an FFmpeg encoder with the settings Sunshine uses, feeds it a busy
// moving picture, and changes the bitrate the way our patch does.
// Build with engine/tests/build.sh. Usage: bitrate_change hevc_qsv [width height]
#include <libavcodec/avcodec.h>
#include <libavutil/opt.h>
#include <libavutil/time.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { FPS = 60, SECONDS = 3 };

static const int plan[] = {15000, 5000, 1500, 12000};

static void set_bitrate(AVCodecContext *c, int kbps) {
  const int64_t before = c->rc_max_rate, after = (int64_t) kbps * 1000;
  c->bit_rate = after - (before - c->bit_rate);
  c->rc_max_rate = after;
  if (c->rc_min_rate > 0) c->rc_min_rate = after;
  c->rc_buffer_size = (int) (c->rc_buffer_size * after / before);
}

int main(int argc, char **argv) {
  const char *name = argc > 1 ? argv[1] : "hevc_qsv";
  const int width = argc > 3 ? atoi(argv[2]) : 1920, height = argc > 3 ? atoi(argv[3]) : 1080;
  const int qsv = strstr(name, "_qsv") != NULL;
  const AVCodec *codec = avcodec_find_encoder_by_name(name);
  if (!codec) return printf("%s: not in this FFmpeg\n", name), 2;

  AVCodecContext *c = avcodec_alloc_context3(codec);
  c->width = width, c->height = height;
  c->time_base = (AVRational) {1, FPS}, c->framerate = (AVRational) {FPS, 1};
  c->pix_fmt = qsv ? AV_PIX_FMT_NV12 : AV_PIX_FMT_YUV420P;
  c->max_b_frames = 0;
  c->gop_size = INT_MAX, c->keyint_min = INT_MAX;
  c->flags = AV_CODEC_FLAG_CLOSED_GOP | AV_CODEC_FLAG_LOW_DELAY;
  c->flags2 |= AV_CODEC_FLAG2_FAST;
  c->strict_std_compliance = FF_COMPLIANCE_UNOFFICIAL;
  c->rc_max_rate = c->bit_rate = plan[0] * 1000;
  AVDictionary *o = NULL;
  if (qsv) {
    c->bit_rate--;
    av_dict_set(&o, "preset", "medium", 0);
    av_dict_set(&o, "forced_idr", "1", 0);
    av_dict_set(&o, "async_depth", "1", 0);
    av_dict_set(&o, "low_delay_brc", "1", 0);
    av_dict_set(&o, "low_power", "1", 0);
  } else {
    c->rc_min_rate = c->rc_max_rate;
    c->rc_buffer_size = plan[0] * 1000 / FPS;
    av_dict_set(&o, "preset", "superfast", 0);
    av_dict_set(&o, "tune", "zerolatency", 0);
  }
  int e = avcodec_open2(c, codec, &o);
  if (e < 0) return printf("%s: can't open: %s\n", name, av_err2str(e)), 2;

  AVFrame *f = av_frame_alloc();
  f->format = c->pix_fmt, f->width = width, f->height = height;
  av_frame_get_buffer(f, 0);
  AVPacket *p = av_packet_alloc();

  int failed = 0, keys = 0, got = 0;
  int64_t slowest = 0;
  for (int step = 0; step < 4; step++) {
    if (step) set_bitrate(c, plan[step]);
    int64_t bytes = 0, first = 0;
    for (int i = 0; i < FPS * SECONDS; i++) {
      const int n = step * FPS * SECONDS + i;
      if ((e = av_frame_make_writable(f)) < 0) return printf("no memory\n"), 2;
      for (int y = 0; y < height; y++)
        for (int x = 0; x < width; x++)
          f->data[0][y * f->linesize[0] + x] = (uint8_t) (((x + n * 5) * 13 ^ (y + n * 3) * 7) + ((x * y + n * 97) >> 5 & 31));
      memset(f->data[1], 128, (size_t) f->linesize[1] * height / 2);
      if (!qsv) memset(f->data[2], 128, (size_t) f->linesize[2] * height / 2);
      f->pts = n;
      const int64_t start = av_gettime_relative();
      if ((e = avcodec_send_frame(c, f)) < 0) return printf("send: %s\n", av_err2str(e)), 1;
      while ((e = avcodec_receive_packet(c, p)) >= 0) {
        got++;
        if (n > 0 && (p->flags & AV_PKT_FLAG_KEY)) keys++;
        if (i < FPS / 2) first += p->size;
        if (i >= FPS / 2) bytes += p->size;
        av_packet_unref(p);
      }
      const int64_t took = av_gettime_relative() - start;
      if (n > 5 && took > slowest) slowest = took;
      if (e != AVERROR(EAGAIN)) return printf("receive: %s\n", av_err2str(e)), 1;
    }
    const double kbps = bytes * 8.0 / 1000 / (SECONDS - 0.5);
    const int ok = kbps < plan[step] * 1.15 && kbps > plan[step] * 0.6;
    failed += !ok;
    printf("%s asked %5d  first half second %6.0f  then %6.0f kbps  %s\n", name, plan[step], first * 8.0 / 1000 * 2, kbps, ok ? "ok" : "MISSED");
  }
  printf("%s frames %d of %d, extra key frames %d, slowest frame %.1f ms\n", name, got, FPS * SECONDS * 4, keys, slowest / 1000.0);
  return failed ? 1 : 0;
}
