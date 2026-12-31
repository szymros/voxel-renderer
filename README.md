# Voxel renderer
WIP voxel renderer
Tech:
- plain wgpu
- ray marching 64 trees
- per face direct lighting with light binning
- diffuse global illumination - caching irradiance in grouped voxel faces (temporal accumulation is a crutch so its laggy)


![Alt Text](./cornell_box.png)

# Perf
![Alt Text](./perf.png)
Pipelines in the image above
- GI
- blit
- main trace 
- depth prepass
- direct light
- hashmap cleanup

# Some videos
