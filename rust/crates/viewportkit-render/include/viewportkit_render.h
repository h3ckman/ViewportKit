/* SPDX-License-Identifier: MPL-2.0 */
/*
 * viewportkit_render.h: ViewportKit's renderer on wgpu, for Swift on Apple platforms and
 * Kotlin (through JNI) on Android.
 *
 * Objects:
 *   VKRContext  the GPU, its queue and the pipelines. One per process.
 *   VKRScene    what's drawn: objects (a mesh, a placement, a colour, flags), the bed, and
 *               the handles. Ids start at 1; 0 is nothing.
 *   VKRTarget   where frames go: a CAMetalLayer or an offscreen texture.
 * Use a scene and a target from one thread at a time.
 *
 * Calls that can fail return VKR_OK or a VKR_ERR_* code, with a message from
 * vkr_last_error() on the same thread. Matrices are column-major; positions are
 * millimetres with Z up; colours linear RGBA.
 */
#ifndef VIEWPORTKIT_RENDER_H
#define VIEWPORTKIT_RENDER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define VKR_OK 0
#define VKR_ERR_UNAVAILABLE 1
#define VKR_ERR_INVALID_ARGUMENT 2
#define VKR_ERR_OUT_OF_MEMORY 3
#define VKR_ERR_SURFACE_LOST 4
#define VKR_ERR_GPU 5
#define VKR_ERR_INTERNAL 6

#define VKR_FLAG_SELECTED 1u
#define VKR_FLAG_HOVERED 2u
#define VKR_FLAG_HIDDEN 4u

#define VKR_HANDLE_ARROW 0u   /* along +X, from -0.5 to 0.5 */
#define VKR_HANDLE_RING 1u    /* radius 1 in the XY plane */
#define VKR_HANDLE_SPHERE 2u  /* radius 0.5 */

typedef struct VKRContext VKRContext;
typedef struct VKRScene VKRScene;
typedef struct VKRTarget VKRTarget;

typedef struct VKRFrame {
    float view[16];        /* world to camera; rigid */
    float projection[16];  /* camera to clip, depth 0...1 */
    float background[4];
} VKRFrame;

typedef struct VKRHandle {
    uint32_t shape;        /* VKR_HANDLE_* */
    float transform[16];
    float color[4];
} VKRHandle;

typedef struct VKRPick {
    uint32_t object;
    float point[3];        /* the surface point, mm */
} VKRPick;

const char *vkr_last_error(void);

/* Slow (tens of milliseconds): once, off the main thread. */
int32_t vkr_context_create(VKRContext **out);
void vkr_context_destroy(VKRContext *context);
size_t vkr_context_describe(const VKRContext *context, char *buffer, size_t capacity);
int32_t vkr_context_wait_idle(const VKRContext *context);

VKRScene *vkr_scene_create(void);
void vkr_scene_destroy(VKRScene *scene);
/* positions (and normals, or NULL for flat shading): vertex_count vertices every `stride`
   floats (3, or 4 for SIMD3<Float>), copied once into GPU memory. */
int32_t vkr_scene_add_mesh(const VKRContext *context, VKRScene *scene, const float *positions, const float *normals,
                           size_t vertex_count, size_t stride, const uint32_t *indices, size_t index_count,
                           uint32_t *out_id);
void vkr_scene_remove(VKRScene *scene, uint32_t id);
int32_t vkr_scene_set_object(VKRScene *scene, uint32_t id, const float *transform, const float *color, uint32_t flags);
bool vkr_scene_is_outside_volume(const VKRScene *scene, uint32_t id);
/* A plate x by y mm from the origin, a grid every grid_step mm, a volume z tall (0: none). */
int32_t vkr_scene_set_bed(const VKRContext *context, VKRScene *scene, float x, float y, float z, float grid_step);
int32_t vkr_scene_set_handles(VKRScene *scene, const VKRHandle *handles, size_t count);
uint64_t vkr_scene_gpu_bytes(const VKRScene *scene);

#if defined(__APPLE__)
int32_t vkr_target_create_metal_layer(const VKRContext *context, void *layer, uint32_t width, uint32_t height,
                                      VKRTarget **out);
#endif
int32_t vkr_target_create_offscreen(const VKRContext *context, uint32_t width, uint32_t height, VKRTarget **out);
int32_t vkr_target_resize(const VKRContext *context, VKRTarget *target, uint32_t width, uint32_t height);
int32_t vkr_target_draw(const VKRContext *context, VKRTarget *target, const VKRScene *scene, const VKRFrame *frame);
/* The object under pixel (x, y), origin top-left; *found says whether there is one. */
int32_t vkr_target_pick(const VKRContext *context, VKRTarget *target, const VKRScene *scene, const VKRFrame *frame,
                        float x, float y, VKRPick *out, bool *found);
int32_t vkr_target_read_pixels(const VKRContext *context, const VKRTarget *target, uint8_t *pixels, size_t capacity);
void vkr_target_destroy(VKRTarget *target);

void vkr_frame_init(VKRFrame *frame);

#ifdef __cplusplus
}
#endif

#endif /* VIEWPORTKIT_RENDER_H */
