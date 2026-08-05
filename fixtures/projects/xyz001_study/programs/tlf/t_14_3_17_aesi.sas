%assert_exists(data=adam.adae, minobs=1);

%big_n(data=adam.adsl, where=SAFFL="Y", trtn=TRT01PN);

proc sort data = adam.adae out = work.ae (where = (TRTEMFL = "Y"));
   by USUBJID AEBODSYS AEDECOD;
run;

data work.aesi;
   set work.ae;
   length AESICAT $40 AESIFL $1 SEVCAT $20 ACTCAT $30 OUTCAT $30;
   AESIFL = "N";

   if index(upcase(AEDECOD), "HEPAT") > 0 then do;
      AESICAT = "Hepatic events";
      AESIFL = "Y";
      if AESEV = "SEVERE" then do;
         SEVCAT = "Severe";
         if AESER = "Y" then do;
            if AEACN = "DRUG WITHDRAWN" then ACTCAT = "Withdrawn, serious, severe";
            else if AEACN = "DOSE REDUCED" then ACTCAT = "Reduced, serious, severe";
            else ACTCAT = "None, serious, severe";
         end;
         else ACTCAT = "Non-serious, severe";
      end;
      else if AESEV = "MODERATE" then SEVCAT = "Moderate";
      else SEVCAT = "Mild";
   end;
   else if index(upcase(AEDECOD), "RENAL") > 0
        or index(upcase(AEDECOD), "NEPHR") > 0 then do;
      AESICAT = "Renal events";
      AESIFL = "Y";
      if AESEV = "SEVERE" then do;
         SEVCAT = "Severe";
         if AESER = "Y" then do;
            if AEACN = "DRUG WITHDRAWN" then ACTCAT = "Withdrawn, serious, severe";
            else if AEACN = "DOSE REDUCED" then ACTCAT = "Reduced, serious, severe";
            else ACTCAT = "None, serious, severe";
         end;
         else ACTCAT = "Non-serious, severe";
      end;
      else if AESEV = "MODERATE" then SEVCAT = "Moderate";
      else SEVCAT = "Mild";
   end;
   else if AEBODSYS = "CARDIAC DISORDERS" then do;
      AESICAT = "Cardiac events";
      AESIFL = "Y";
      if AESEV = "SEVERE" then SEVCAT = "Severe";
      else if AESEV = "MODERATE" then SEVCAT = "Moderate";
      else SEVCAT = "Mild";
      if AESER = "Y" then ACTCAT = "Serious";
      else ACTCAT = "Non-serious";
   end;
   else if index(upcase(AEDECOD), "RASH") > 0
        or index(upcase(AEDECOD), "DERMATITIS") > 0
        or index(upcase(AEDECOD), "URTICARIA") > 0
        or index(upcase(AEDECOD), "PRURITUS") > 0 then do;
      AESICAT = "Skin events";
      AESIFL = "Y";
      if AESEV = "SEVERE" then SEVCAT = "Severe";
      else if AESEV = "MODERATE" then SEVCAT = "Moderate";
      else SEVCAT = "Mild";
   end;
   else if AEBODSYS = "INFECTIONS AND INFESTATIONS" then do;
      AESICAT = "Infections";
      AESIFL = "Y";
      if AESER = "Y" then do;
         if AEOUT = "FATAL" then OUTCAT = "Fatal";
         else if AEOUT = "NOT RECOVERED" then OUTCAT = "Not recovered";
         else OUTCAT = "Recovered";
      end;
      else OUTCAT = "Non-serious";
      if AESEV = "SEVERE" then SEVCAT = "Severe";
      else if AESEV = "MODERATE" then SEVCAT = "Moderate";
      else SEVCAT = "Mild";
   end;

   if AESIFL = "Y";
run;

proc sort data = work.aesi;
   by TRT01PN AESICAT SEVCAT;
run;

proc freq data = work.aesi noprint;
   tables TRT01PN * AESICAT * SEVCAT / out = work.f (drop = percent);
run;

data work.res;
   set work.f;
   length ROWLABEL $60 RESULT $16;
   ROWLABEL = catx(" - ", AESICAT, SEVCAT);
   select (TRT01PN);
      when (0) %pct(n=count, big_n=&bign0, out=RESULT);
      when (1) %pct(n=count, big_n=&bign1, out=RESULT);
      when (2) %pct(n=count, big_n=&bign2, out=RESULT);
      otherwise RESULT = "";
   end;
   GRPORD = 1;
run;

%make_table(data=work.res, out=t_14_3_17_aesi, num=14.3.17,
            title1=Adverse Events of Special Interest,
            pop=Safety Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
