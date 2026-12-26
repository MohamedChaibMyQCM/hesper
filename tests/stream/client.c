// A Moonlight client without a window: it receives a stream, throws the
// picture away, and prints what arrived each second. Started by run.py.
// Usage: client address rtsp-url app-version codec-support key-hex key-id kbps seconds [file for the video]
// HESPER_FPS in the environment asks for another frame rate than 60.
// HESPER_PAD plays with a controller, and names the file for what happened.
#include <Limelight.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

static atomic_int frames, bytes, missing, ended;
static int last_frame;
static FILE *video_file;

static int on_frame(PDECODE_UNIT unit) {
  if (last_frame && unit->frameNumber > last_frame + 1) missing += unit->frameNumber - last_frame - 1;
  last_frame = unit->frameNumber;
  frames++;
  bytes += unit->fullLength;
  if (video_file)
    for (PLENTRY part = unit->bufferList; part; part = part->next) fwrite(part->data, 1, part->length, video_file);
  return DR_OK;
}
static void on_end(int code) {
  fprintf(stderr, "stream ended: %d\n", code);
  ended = 1;
}
static void on_failed(int stage, int code) {
  fprintf(stderr, "%s failed: %d\n", LiGetStageName(stage), code);
}

static FILE *pad_file;
static void on_rumble(unsigned short number, unsigned short low, unsigned short high) {
  if (pad_file) fprintf(pad_file, "rumble %u %u %u\n", number, low, high), fflush(pad_file);
}

// Every button for a moment, then both sticks and triggers from end to end.
static DWORD WINAPI play(void *unused) {
  (void) unused;
  static const int buttons[] = {A_FLAG, B_FLAG, X_FLAG, Y_FLAG, LB_FLAG, RB_FLAG, PLAY_FLAG, BACK_FLAG, LS_CLK_FLAG, RS_CLK_FLAG, SPECIAL_FLAG, UP_FLAG, DOWN_FLAG, LEFT_FLAG, RIGHT_FLAG};
  Sleep(3000);
  LiSendControllerArrivalEvent(0, 1, LI_CTYPE_XBOX, 0xFFFF, LI_CCAP_ANALOG_TRIGGERS | LI_CCAP_RUMBLE);
  Sleep(2000);
  int rounds = 0;
  for (; rounds < 30 && !ended; rounds++) {
    for (int i = 0; i < 15; i++) {
      LiSendMultiControllerEvent(0, 1, buttons[i], 0, 0, 0, 0, 0, 0);
      Sleep(50);
      LiSendMultiControllerEvent(0, 1, 0, 0, 0, 0, 0, 0, 0);
      Sleep(50);
    }
    LiSendMultiControllerEvent(0, 1, 0, 255, 0, 32767, -32768, -32768, 32767);
    Sleep(50);
    LiSendMultiControllerEvent(0, 1, 0, 0, 255, -32768, 32767, 32767, -32768);
    Sleep(50);
    LiSendMultiControllerEvent(0, 1, 0, 0, 0, 0, 0, 0, 0);
    Sleep(400);
  }
  fprintf(pad_file, "rounds %d\n", rounds), fflush(pad_file);
  return 0;
}

int main(int argc, char **argv) {
  if (argc != 9 && argc != 10) return 2;
  if (argc == 10 && !(video_file = fopen(argv[9], "wb"))) return 2;
  setvbuf(stdout, NULL, _IONBF, 0);
  SERVER_INFORMATION server;
  LiInitializeServerInformation(&server);
  server.address = argv[1];
  server.rtspSessionUrl = argv[2];
  server.serverInfoAppVersion = argv[3];
  server.serverCodecModeSupport = atoi(argv[4]);

  STREAM_CONFIGURATION config;
  LiInitializeStreamConfiguration(&config);
  config.width = 1920, config.height = 1080, config.fps = getenv("HESPER_FPS") ? atoi(getenv("HESPER_FPS")) : 60;
  config.bitrate = atoi(argv[7]);
  config.packetSize = 1024;
  config.streamingRemotely = STREAM_CFG_REMOTE;
  config.audioConfiguration = AUDIO_CONFIGURATION_STEREO;
  config.supportedVideoFormats = VIDEO_FORMAT_H264 | VIDEO_FORMAT_H265;
  config.encryptionFlags = ENCFLG_ALL;
  for (int i = 0; i < 16; i++) {
    unsigned value;
    if (sscanf(argv[5] + i * 2, "%2x", &value) != 1) return 2;
    config.remoteInputAesKey[i] = (char) value;
  }
  const unsigned id = (unsigned) strtoul(argv[6], NULL, 10);
  for (int i = 0; i < 4; i++) config.remoteInputAesIv[i] = (char) (id >> (24 - 8 * i));

  CONNECTION_LISTENER_CALLBACKS connection;
  LiInitializeConnectionCallbacks(&connection);
  connection.connectionTerminated = on_end;
  connection.stageFailed = on_failed;
  connection.rumble = on_rumble;
  DECODER_RENDERER_CALLBACKS video;
  LiInitializeVideoCallbacks(&video);
  video.submitDecodeUnit = on_frame;
  video.capabilities = CAPABILITY_DIRECT_SUBMIT | CAPABILITY_REFERENCE_FRAME_INVALIDATION_AVC | CAPABILITY_REFERENCE_FRAME_INVALIDATION_HEVC;

  if (LiStartConnection(&server, &config, &connection, &video, NULL, NULL, 0, NULL, 0)) return 1;
  if (getenv("HESPER_PAD") && (pad_file = fopen(getenv("HESPER_PAD"), "w"))) CreateThread(NULL, 0, play, NULL, 0, NULL);
  const int seconds = atoi(argv[8]);
  for (int s = 1; s <= seconds && !ended; s++) {
    Sleep(1000);
    uint32_t delay = 0, spread = 0;
    LiGetEstimatedRttInfo(&delay, &spread);
    printf("%d %d %d %d %u\n", s, atomic_exchange(&frames, 0), atomic_exchange(&missing, 0), atomic_exchange(&bytes, 0) / 125, delay);
  }
  LiStopConnection();
  if (video_file) fclose(video_file);
  return 0;
}
