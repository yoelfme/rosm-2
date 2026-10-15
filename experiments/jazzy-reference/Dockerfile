FROM docker.io/library/ros@sha256:ec00a06df4f573a86e4336c4585940f7f614646ef22675ace1b3e14ee0a82cb3
LABEL org.rosm2.purpose="reference-calibration"
ENV DEBIAN_FRONTEND=noninteractive \
    LIBGL_ALWAYS_SOFTWARE=true \
    GALLIUM_DRIVER=llvmpipe \
    ROS_DOMAIN_ID=73 \
    RMW_IMPLEMENTATION=rmw_fastrtps_cpp
COPY debs /reference-debs
COPY tools/bundle.py tools/prepare.py tools/debs.lock.json tools/packages.lock.tsv /reference-tools/
RUN python3 /reference-tools/bundle.py --verify /reference-debs && \
    apt-get install --no-install-recommends -y /reference-debs/*.deb && \
    dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\n' > /tmp/packages.tsv && \
    diff -u /reference-tools/packages.lock.tsv /tmp/packages.tsv && \
    rm -rf /reference-debs
COPY tools /reference-tools
COPY sources /reference/sources
RUN bash -c 'source /opt/ros/jazzy/setup.bash; python3 /reference-tools/prepare.py /reference' > /tmp/assets.json
CMD ["sleep", "infinity"]
