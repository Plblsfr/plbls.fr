FROM maven:3.9-eclipse-temurin-21 AS domaine-jetable
WORKDIR /build
COPY deploy/socle/keycloak/domaine-jetable .
RUN mvn -q -B package

FROM quay.io/keycloak/keycloak:26.8.2
COPY --from=domaine-jetable /build/target/keycloak-domaine-jetable.jar /opt/keycloak/providers/
COPY deploy/socle/keycloak/login /opt/keycloak/themes/plbls-theme/login
COPY web/socle/vendor/plbls-ui/tokens.min.css /opt/keycloak/themes/plbls-theme/login/resources/vendor/plbls-ui/
COPY deploy/socle/keycloak/realm-default.json /opt/keycloak/data/import/
COPY deploy/socle/keycloak/keycloak.conf /opt/keycloak/conf/
RUN /opt/keycloak/bin/kc.sh build
