/* NEAR-MISS — every dataset read here is also produced here, so nothing
   crosses the project boundary. */
data work.staging;
   set work.staging_source;
run;

data work.staging_source;
   x = 1;
run;

data work.subjects;
   set work.staging;
run;
