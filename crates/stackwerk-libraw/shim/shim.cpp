// StackWerk's thin C interface to LibRaw (own code).
//
// LibRaw is used under the terms of the CDDL-1.0 (see third_party/libraw).
// The shim fixes the neutral decoding settings StackWerk needs: camera white
// balance, no automatic brightness, linear 16-bit output in a wide-gamut
// linear color space, chosen demosaic quality.

#include <cstring>

#include "libraw/libraw.h"

extern "C" {

struct sw_raw_options {
  int quality;     // LibRaw user_qual: 0 linear, 1 VNG, 2 PPG, 3 AHD, 4 DCB, 11 DHT, 12 AAHD
  int half_size;   // 1: half-size output without demosaicing
  int output_color; // LibRaw output_color (8 = Rec. 2020)
};

struct sw_raw_result {
  int status;             // 0 = success, otherwise a LibRaw error code
  char message[256];      // error text
  libraw_processed_image_t *image;
  char make[64];
  char model[64];
  char lens[128];
  float iso;
  float shutter;
  float aperture;
  float focal_length;
  long long timestamp;
};

static void sw_fail(sw_raw_result *result, int status) {
  result->status = status;
  std::strncpy(result->message, libraw_strerror(status), sizeof(result->message) - 1);
}

void sw_raw_decode(const unsigned char *buffer, size_t size, const sw_raw_options *options,
                   sw_raw_result *result) {
  std::memset(result, 0, sizeof(*result));
  libraw_data_t *raw = libraw_init(0);
  if (raw == nullptr) {
    sw_fail(result, LIBRAW_UNSUFFICIENT_MEMORY);
    return;
  }
  raw->params.use_camera_wb = 1;
  raw->params.use_camera_matrix = 1;
  raw->params.no_auto_bright = 1;
  raw->params.output_bps = 16;
  raw->params.gamm[0] = 1.0;
  raw->params.gamm[1] = 1.0;
  raw->params.highlight = 0;
  raw->params.user_qual = options->quality;
  raw->params.half_size = options->half_size;
  raw->params.output_color = options->output_color;

  int status = libraw_open_buffer(raw, buffer, size);
  if (status == LIBRAW_SUCCESS) {
    status = libraw_unpack(raw);
  }
  if (status == LIBRAW_SUCCESS) {
    status = libraw_dcraw_process(raw);
  }
  if (status == LIBRAW_SUCCESS) {
    result->image = libraw_dcraw_make_mem_image(raw, &status);
  }
  if (status != LIBRAW_SUCCESS || result->image == nullptr) {
    sw_fail(result, status == LIBRAW_SUCCESS ? LIBRAW_UNSPECIFIED_ERROR : status);
    libraw_close(raw);
    return;
  }
  std::strncpy(result->make, raw->idata.make, sizeof(result->make) - 1);
  std::strncpy(result->model, raw->idata.model, sizeof(result->model) - 1);
  std::strncpy(result->lens, raw->lens.Lens, sizeof(result->lens) - 1);
  result->iso = raw->other.iso_speed;
  result->shutter = raw->other.shutter;
  result->aperture = raw->other.aperture;
  result->focal_length = raw->other.focal_len;
  result->timestamp = static_cast<long long>(raw->other.timestamp);
  libraw_close(raw);
}

void sw_raw_free(sw_raw_result *result) {
  if (result->image != nullptr) {
    libraw_dcraw_clear_mem(result->image);
    result->image = nullptr;
  }
}

const char *sw_raw_version(void) { return libraw_version(); }

}  // extern "C"
