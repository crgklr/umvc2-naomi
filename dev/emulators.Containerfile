# podman build -t umvc2-flycast -f dev/emulators.Containerfile dev
FROM registry.fedoraproject.org/fedora:44
RUN dnf -y -q install --setopt=install_weak_deps=False xorg-x11-server-Xvfb mesa-dri-drivers mesa-libGL mesa-libEGL mesa-vulkan-drivers vulkan-loader ImageMagick xdotool squashfs-tools SDL2 libcurl alsa-lib pulseaudio-libs lua-libs libzip && dnf clean all
