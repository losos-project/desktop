use super::*;

#[test]
fn the_requests_are_the_kernels() {
    assert_eq!(Call::Version.request::<DrmVersion>(), 0xc040_6400);
    assert_eq!(Call::Getparam.request::<VirtgpuGetparam>(), 0xc010_6443);
}

#[test]
fn what_is_not_a_drm_node_is_not_virtio_gpu() {
    assert!(VirtioGpu::from_node(File::open("/dev/null").unwrap()).is_none());
    assert!(VirtioGpu::from_node(File::open("/").unwrap()).is_none());
}
