// Does a running encoder obey a new bitrate, and how fast?
//
// Opens an FFmpeg encoder with the settings Sunshine uses, feeds it a moving
// picture, and changes the bitrate in one of these ways:
//   change   set new values on the running encoder (what our patch does)
//   reopen   close it and open a new one, which costs a key frame
// Build with engine/tests/build.sh.
// Set PLAN and OPTIONS (see the code) to try other steps and encoder options.
// Usage: bitrate_change hevc_qsv [change|reopen] [text|noise] [width height]
#include <libavcodec/avcodec.h>
#include <libavutil/opt.h>
#include <libavutil/time.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { FPS = 60, SECONDS = 3, STEPS = 7 };

static int plan[STEPS] = {15000, 5000, 1500, 3000, 1000, 8000, 20000};

static void set_bitrate(AVCodecContext *c, int kbps) {
  const int64_t before = c->rc_max_rate, after = (int64_t) kbps * 1000;
  c->bit_rate = after - (before - c->bit_rate);
  c->rc_max_rate = after;
  if (c->rc_min_rate > 0) c->rc_min_rate = after;
  c->rc_buffer_size = (int) (c->rc_buffer_size * after / before);
}

static AVCodecContext *open_encoder(const char *name, int width, int height, int kbps) {
  const int qsv = strstr(name, "_qsv") != NULL;
  const AVCodec *codec = avcodec_find_encoder_by_name(name);
  if (!codec) return NULL;
  AVCodecContext *c = avcodec_alloc_context3(codec);
  c->width = width, c->height = height;
  c->time_base = (AVRational) {1, FPS}, c->framerate = (AVRational) {FPS, 1};
  c->pix_fmt = qsv ? AV_PIX_FMT_NV12 : AV_PIX_FMT_YUV420P;
  c->max_b_frames = 0;
  c->gop_size = INT_MAX, c->keyint_min = INT_MAX;
  c->flags = AV_CODEC_FLAG_CLOSED_GOP | AV_CODEC_FLAG_LOW_DELAY;
  c->flags2 |= AV_CODEC_FLAG2_FAST;
  c->strict_std_compliance = FF_COMPLIANCE_UNOFFICIAL;
  c->rc_max_rate = c->bit_rate = (int64_t) kbps * 1000;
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
    c->rc_buffer_size = kbps * 1000 / FPS;
    av_dict_set(&o, "preset", "superfast", 0);
    av_dict_set(&o, "tune", "zerolatency", 0);
  }
  // Extra options to try, for example OPTIONS="max_frame_size=20000:preset=veryfast"
  if (getenv("OPTIONS")) av_dict_parse_string(&o, getenv("OPTIONS"), "=", ":", 0);
  const int e = avcodec_open2(c, codec, &o);
  av_dict_free(&o);
  if (e < 0) {
    printf("%s: can't open: %s\n", name, av_err2str(e));
    avcodec_free_context(&c);
  }
  return c;
}

// "text": sharp marks on a plain page, scrolling, like reading on a desktop.
// "noise": detail that changes everywhere, the hardest case there is.
static void draw(AVFrame *f, int n, int noise) {
  for (int y = 0; y < f->height; y++) {
    uint8_t *line = f->data[0] + y * f->linesize[0];
    const int row = y + n * 6;
    for (int x = 0; x < f->width; x++) {
      if (noise) {
        line[x] = (uint8_t) (((x + n * 5) * 13 ^ (y + n * 3) * 7) + ((x * y + n * 97) >> 5 & 31));
      } else {
        const unsigned cell = (unsigned) (x / 3) * 2654435761u ^ (unsigned) (row / 3) * 40503u * 65537u;
        const int in_line = row % 28 < 15 && x > 80 && x < f->width - 80;
        line[x] = in_line && (cell >> 13 & 7) < 3 ? 30 : 235;
      }
    }
  }
}

int main(int argc, char **argv) {
  const char *name = argc > 1 ? argv[1] : "hevc_qsv";
  const int reopen = argc > 2 && !strcmp(argv[2], "reopen");
  const int noise = argc > 3 && !strcmp(argv[3], "noise");
  const int width = argc > 5 ? atoi(argv[4]) : 1920, height = argc > 5 ? atoi(argv[5]) : 1080;
  // PLAN="1500 5000" replaces the first steps.
  const char *wanted = getenv("PLAN");
  for (int i = 0; wanted && *wanted && i < STEPS; i++) plan[i] = (int) strtol(wanted, (char **) &wanted, 10);
  AVCodecContext *c = open_encoder(name, width, height, plan[0]);
  if (!c) return printf("%s: not available\n", name), 2;

  AVFrame *f = av_frame_alloc();
  f->format = c->pix_fmt, f->width = width, f->height = height;
  if (av_frame_get_buffer(f, 0) < 0) return 2;
  AVPacket *p = av_packet_alloc();

  int failed = 0, e;
  printf("%s, %s, %s\n", name, reopen ? "reopen" : "change", noise ? "noise" : "text");
  for (int step = 0; step < STEPS; step++) {
    int64_t switching = av_gettime_relative();
    if (step && reopen) {
      avcodec_free_context(&c);
      if (!(c = open_encoder(name, width, height, plan[step]))) return 1;
    } else if (step) {
      set_bitrate(c, plan[step]);
    }
    switching = av_gettime_relative() - switching;
    int64_t bytes = 0, first = 0, slowest = 0;
    int keys = 0, largest = 0, later = 0;
    for (int i = 0; i < FPS * SECONDS; i++) {
      const int n = step * FPS * SECONDS + i;
      if (av_frame_make_writable(f) < 0) return 2;
      draw(f, n, noise);
      memset(f->data[1], 128, (size_t) f->linesize[1] * height / 2);
      if (f->data[2]) memset(f->data[2], 128, (size_t) f->linesize[2] * height / 2);
      f->pts = n;
      const int64_t start = av_gettime_relative();
      if ((e = avcodec_send_frame(c, f)) < 0) return printf("send: %s\n", av_err2str(e)), 1;
      while ((e = avcodec_receive_packet(c, p)) >= 0) {
        if (n > 0 && (p->flags & AV_PKT_FLAG_KEY)) keys++;
        if (p->size > largest) largest = p->size;
        if (i > 5 && p->size > later) later = p->size;
        *(i < FPS / 2 ? &first : &bytes) += p->size;
        av_packet_unref(p);
      }
      const int64_t took = av_gettime_relative() - start;
      if (n > 5 && took > slowest) slowest = took;
      if (e != AVERROR(EAGAIN)) return printf("receive: %s\n", av_err2str(e)), 1;
    }
    const double kbps = bytes * 8.0 / 1000 / (SECONDS - 0.5);
    const int ok = kbps < plan[step] * 1.15; // Below is fine: an easy picture needs less.
    failed += !ok;
    printf("  asked %5d: first half second %6.0f, then %6.0f kbps, biggest frame %4d KB, after the change %4d KB, slowest %5.1f ms, switch %5.1f ms, key frames %d  %s\n",
      plan[step], first * 8.0 / 1000 * 2, kbps, largest / 1000, later / 1000, slowest / 1000.0, switching / 1000.0, keys, ok ? "ok" : "TOO MUCH");
  }
  return failed ? 1 : 0;
}
