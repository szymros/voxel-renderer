# Voxel renderer
WIP voxel renderer
Tech:
- plain wgpu
- ray marching 64 trees
- per face direct lighting with light binning
- diffuse global illumination - caching irradiance in grouped voxel faces (temporal accumulation is a crutch so its laggy)


![Alt Text](./cornell_box.png)

# Perf
Measured on sponza. Take with a grain of salt because its highly geometry dependent
![Alt Text](./perf.png)
Pipelines in the image above
- GI
- blit
- main trace 
- depth prepass
- direct light
- hashmap cleanup

# Showcase
https://github.com/user-attachments/assets/e6457a4b-bac2-4cf9-b5bd-a87ec4b6ef57

https://github.com/user-attachments/assets/a8ce0c68-cb85-4bb9-a7ca-bec8115c57d6


